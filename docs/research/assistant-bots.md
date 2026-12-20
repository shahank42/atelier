# What Atelier should borrow from personal assistants

## What to build first

1. **Let people check and correct what a room remembers.** If a person says “except Fridays,” keep a link to those words beside the saved preference. Let them change it or forget it. This helps every later answer in that room. [Atelier’s plan](../front-desk.md#context-and-memory-are-provisional) · [How Rakazo handles clearing a conversation](https://github.com/elie222/rakazo/blob/d4db656ac589f1cd03ea3c2bb4ed189f4f92517d/apps/api/src/threads/thread-memory.ts#L6-L22)
2. **Make long jobs easy to follow and fix.** Keep one update beside the work. When a draft arrives, let the person send it back with a note and compare the next version. If work stops, say what finished and what they can do next. [OpenMausBot’s review steps](https://github.com/milind-soni/OpenMausBot/blob/a227aaf37b518e173c0a81a146ed89b6ae01c901/server/board/handoff.ts#L65-L75) · [Examples of failure messages](https://github.com/HKUDS/nanobot/blob/ceb474aac3217ee48923ce972e0ccf4b2b33d17d/nanobot/channels/turn_notices.py#L4-L17)
3. **Show exactly what will leave the room.** Before sending an email, show the account, recipient and final text. Ask again if any of them changes. Only the person who connected the account should be able to confirm. [Rakazo’s ownership checks](https://github.com/elie222/rakazo/blob/d4db656ac589f1cd03ea3c2bb4ed189f4f92517d/apps/api/src/integrations/mcp-approval.ts#L340-L347) · [DuskBot’s permission choices](https://github.com/DuskBotAI/duskbot/blob/5e82b00286ebf505ecbca8ad4f132454d74b3bc3/docs/approval-levels.md#L34-L46)
4. **Start with reminders people ask for.** Show the next time in their time zone and give them a way to cancel. A missed reminder should say when it was due. Save routine check-ins for people who request them. [Scheduling options](https://github.com/HKUDS/nanobot/blob/ceb474aac3217ee48923ce972e0ccf4b2b33d17d/nanobot/cron/types.py#L10-L20) · [Missed and failed runs](https://github.com/HKUDS/nanobot/blob/ceb474aac3217ee48923ce972e0ccf4b2b33d17d/nanobot/cron/service.py#L620-L637)
5. **Add one way to reach a room away from the desk.** Try Telegram first. Keep one answer together when it fits. Split long replies at readable boundaries and show activity while work continues. Test sending a correction from the phone before adding WhatsApp. [Telegram formatting](https://github.com/HKUDS/nanobot/blob/ceb474aac3217ee48923ce972e0ccf4b2b33d17d/nanobot/channels/telegram/runtime.py#L399-L421) · [Activity signal](https://github.com/HKUDS/nanobot/blob/ceb474aac3217ee48923ce972e0ccf4b2b33d17d/nanobot/channels/telegram/runtime.py#L2234-L2241) · [WhatsApp connection](https://github.com/HKUDS/nanobot/blob/ceb474aac3217ee48923ce972e0ccf4b2b33d17d/nanobot/channels/whatsapp/connect.py#L1-L30)

## What we checked

All three names matched exactly on GitHub. [DuskBotAI/duskbot](https://github.com/DuskBotAI/duskbot/blob/5e82b00286ebf505ecbca8ad4f132454d74b3bc3/docs/approval-levels.md), [milind-soni/OpenMausBot](https://github.com/milind-soni/OpenMausBot/blob/a227aaf37b518e173c0a81a146ed89b6ae01c901/server/board/handoff.ts) and [elie222/rakazo](https://github.com/elie222/rakazo/blob/d4db656ac589f1cd03ea3c2bb4ed189f4f92517d/apps/api/src/threads/thread-memory.ts) each describe themselves as Grok Bot alternatives. [HKUDS/nanobot](https://github.com/HKUDS/nanobot/blob/ceb474aac3217ee48923ce972e0ccf4b2b33d17d/README.md) adds a useful comparison for messaging and scheduled work. Links pin the shallow clones reviewed. This was a source review. We did not run the bots or connect accounts.

Atelier already separates conversation from durable work. [Front Desk](../../packages/server/src/front-desk/coordinator.ts#L22-L47) answers quick questions, sends independent requests to separate tasks, distinguishes edits from retries and reads saved room instructions. The [worker](../../packages/server/src/tasks/worker.ts#L44-L65) works sequentially and can ask for input or use [web search](../../packages/server/src/search/web-search.ts). Keep one voice in the room. A request for a plan can produce a draft without turning every greeting into a checklist.

## Memory verdict

**Keep Atelier’s plan. Borrow nanobot’s summaries and Rakazo’s cleanup.** The repository has a [provisional memory design](../front-desk.md#context-and-memory-are-provisional), with no separate Supermemory specification found. It calls for room purpose, summaries and open decisions alongside independently retrievable originals. The [current selector](../../packages/server/src/memory/history.ts#L3-L42) gives an explicit same-room quote priority over up to 20 recent messages with a soft 24,000-character budget. It also ranks selected and recently discussed work. That already handles “change this one” when the person points to an old answer.

Nanobot separates [profile, notes, wiki and journal](https://github.com/HKUDS/nanobot/blob/ceb474aac3217ee48923ce972e0ccf4b2b33d17d/nanobot/agent/memory.py#L84-L96). Its [summary checkpoint](https://github.com/HKUDS/nanobot/blob/ceb474aac3217ee48923ce972e0ccf4b2b33d17d/nanobot/session/manager.py#L146-L169) inserts a hidden marker and advances the replay boundary. A summary can omit “except Fridays.” Creating it leaves the originals in the session. Use a summary to find a likely decision, then fetch its source before quoting it. Never infer permission to send from a remembered preference.

Rakazo [passes the conversation and its generation to memory cleanup](https://github.com/elie222/rakazo/blob/d4db656ac589f1cd03ea3c2bb4ed189f4f92517d/apps/api/src/threads/thread-memory.ts#L6-L22). For Atelier, distinguish forgetting a preference from deleting a conversation. Forgetting should stop future recall and prevent an old summary from restoring the preference. Clearing the room should also clear derived notes. Test both after restart, with a second room containing similar text.

## Instructions worth borrowing

From [nanobot’s persona](https://github.com/HKUDS/nanobot/blob/ceb474aac3217ee48923ce972e0ccf4b2b33d17d/nanobot/templates/SOUL.md#L5-L11):

- “Keep responses short unless depth is asked for.” Use this for quick answers. Let a requested report stay detailed.
- “Say what I know, flag what I don't, and never fake confidence.” After a failed search, identify what remains unverified.

Nanobot’s [profile template](https://github.com/HKUDS/nanobot/blob/ceb474aac3217ee48923ce972e0ccf4b2b33d17d/nanobot/templates/USER.md#L5-L23) separates language, time zone and response length. Ask for time zone at the first ambiguous reminder. Save a preference only when the person agrees, and show whether it applies here or everywhere.

## Missing pieces in delivery order

These are gaps in the reviewed Atelier flow. Each step has a concrete check.

| Order | Addition | Check before moving on |
| --- | --- | --- |
| 1 | Editable room memories with source links | Quote an old exception after 30 messages. Correct it, forget it and verify it stays forgotten. |
| 2 | Review and return on a specific draft, with a recovery message | Return version one while version two is arriving. Feedback stays attached to the right draft. [OpenMausBot](https://github.com/milind-soni/OpenMausBot/blob/a227aaf37b518e173c0a81a146ed89b6ae01c901/server/board/handoff.ts#L65-L75) requires feedback for a return. |
| 3 | Account connections and single-use confirmation for outward actions | Reject a different person’s click and recheck access on resume. [Rakazo](https://github.com/elie222/rakazo/blob/d4db656ac589f1cd03ea3c2bb4ed189f4f92517d/apps/api/src/integrations/mcp-approval.ts#L510-L519) checks access again. Its [OAuth tests](https://github.com/elie222/rakazo/blob/d4db656ac589f1cd03ea3c2bb4ed189f4f92517d/apps/api/src/integrations/router-mcp.test.ts#L70-L100) cover credentials for an MCP connection. Connecting an account alone should never authorize a send. |
| 4 | One-time and recurring reminders | Restart before a reminder fires. Deliver once or explain the miss. Nanobot [migrates old heartbeat settings](https://github.com/HKUDS/nanobot/blob/ceb474aac3217ee48923ce972e0ccf4b2b33d17d/nanobot/cli/legacy_heartbeat.py#L48-L80) into scheduled work. Use one scheduling system. |
| 5 | Room-linked messaging | Send a long formatted reply and interrupt it. Keep chunks in order and stop the activity signal. Nanobot refreshes typing every four seconds. That interval says nothing about how long to delay messages. |
| 6 | Browser actions with a visible record | Start read-only. If a submission times out, show the last confirmed step and check the destination before retrying. [OpenMausBot](https://github.com/milind-soni/OpenMausBot/blob/a227aaf37b518e173c0a81a146ed89b6ae01c901/server/browser-evidence.ts#L1-L38) limits stored screenshots and [skips captures under pressure](https://github.com/milind-soni/OpenMausBot/blob/a227aaf37b518e173c0a81a146ed89b6ae01c901/server/browser-evidence.ts#L171-L187). Keep private pages out of routine captures. |

One default to avoid is [DuskBot’s full access for ordinary new conversations](https://github.com/DuskBotAI/duskbot/blob/5e82b00286ebf505ecbca8ad4f132454d74b3bc3/docs/approval-levels.md#L34-L45). Its hosted company setup has a different default. Adopt the distinction between reading and sending while keeping the decision about sending with the person.
