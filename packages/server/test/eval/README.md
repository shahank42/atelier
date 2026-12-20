# Front desk routing eval

Run from the repository root. The normal test suite checks the fixtures and scorer offline.
The commands below send synthetic conversations to Google and consume quota.
Use an existing Gemini API key from a project where you have verified billing is disabled.
The runner cannot check billing from the key. Keep it out of files and command history.

```bash
read -rs GEMINI_FREE_API_KEY
export GEMINI_FREE_API_KEY
out=$(mktemp -d)
echo "$out"
for model in gemini-3.1-flash-lite gemini-3.5-flash-lite; do
  bun packages/server/test/eval/live.ts cases "$model" > "$out/$model.jsonl" || break
done
unset GEMINI_FREE_API_KEY
```

Use `hard` in place of `cases` for the separate 11-turn suite. Run models sequentially.
Requests start at least 6.25 seconds apart by default. Set `EVAL_INTERVAL_MS` to match
the project's quota (minimum 5000). Pacing counts toward the 90-second turn limit
and 240-second ten-task limit. A provider error or timeout stops the run with a
nonzero exit code. Keep partial runs separate and restart from the first turn.

Each run creates a temporary SQLite database and a local Atelier server. It submits
the same ordered prompts through the typed HTTP API. The loopback adapter forwards
model requests to Google's OpenAI-compatible endpoint, preserves tool signatures and
returns JSON. This bypasses OpenRouter streaming. The room drafter uses the app's
placeholder. No external calendar or email accounts are connected.

Each fixture row gives the step ID, room alias, text, expected route and optional
earlier steps to attach. Compare the 16 primary rows by step ID. Each JSON line
records the model, prompt and reply, tool calls, room state and affected tasks.
The score on stderr counts matching rows over the whole suite, including missing
prerequisites as misses. A new task or batch must match the count without revising
another task. A revision must change only the named task. Reads, questions and
clarifications must use the expected final tool and target without changing tasks.
A direct reply must copy the selected output without a provider call.

Review task status, output accuracy and unintended room changes separately. A failed
task can still match the requested route. Timing includes pacing and model output
can vary between runs.

Use `conversation` for the 13-turn interaction suite. The JSON lines include
reply word counts, question marks and a brevity check (1 to 40 words, up to 12
for thanks and withdrawal). Closing turns must also match the expected route
without a follow-up question. The calculation must return exactly `45` after
trimming whitespace. Turns that require no work report whether the task list
had any additions or revisions. These checks are separate from routing accuracy.

The adapter retries once after a 503 or a 25-second upstream timeout, with the
same pacing. Both suites with unsupported requests expect an explicit limitation.

Run `references` to exercise the saved-task follow-ups independently. This suite explicitly requests persistence. The original `cases` fixture retains its standalone rice question, which may now be answered directly. When this happens its two attachment turns have no prerequisite. Report those skips separately.
