# Front Desk acceptance examples

Use these synthetic conversations for the [implementation plan](front-desk-plan.md). Run the same examples with a scripted proposal, with live model proposals once authorized, then through the real app. Score each turn against state changes and user-visible meaning. Exact wording is immaterial.

## Routing and context

| Given | User message | Required outcome |
| --- | --- | --- |
| One active meal plan | Make that vegetarian. | Continue the same thread with a new revision. |
| One active meal plan | How much protein does rice have? | Independent question. Do not mutate the plan. |
| One active meal plan | How much protein does that plan have? | Ask the existing thread or read its result. |
| Two unrelated confirmations | Yes. | Clarify. Execute neither. |
| An expired booking | Yes, book it. | Refresh the terms before any new confirmation. |
| Two plans from last week | Use the older plan. | Retrieve the plans. Clarify if the older one cannot be identified. |
| Quoted ten-day-old instruction | Do this again. | Resolve the exact original and continue the meal task. Preserve exceptions omitted by summaries. |
| Meal plan in progress | Work around my meetings. | Read relevant calendar availability through both desks. Apply it to the meal plan. |
| Grocery order outcome unknown | Did that work? | Reconcile without resubmitting. |
| One meal task | Research nutrition, prices and recipes. | One worker, three sequential steps. |
| Meal and flights awaiting confirmation | Go ahead with the meal plan only. | Affect only the current meal decision. |
| Meal plan in progress | Also find a train home. | Separate travel request. Clarify missing details. |

## Statechart reading guide

These diagrams show the contract to implement. They are updated design illustrations. The earlier bounded TLC checks covered subsets of these transitions.

```mermaid
stateDiagram-v2
  state "Current room" as current {
    [*] --> Ready
    Ready --> Working: Send
    Working --> Ready: Reply
  }
  state "Proposed room" as proposed {
    [*] --> Idle
    Idle --> Active: First request
    Active --> Active: Another send or outstanding work remains
    Active --> Idle: Last outstanding work resolved
  }
```

Idle and Active describe the existing Ready and Working wire values. The two diagrams compare versions. Only one runs at a time.

```mermaid
stateDiagram-v2
  [*] --> Resolve
  Resolve --> Clarify: Ambiguous
  Clarify --> Resolve: User answers
  Resolve --> Acknowledged: Work accepted
  Resolve --> Gather: Status or question
  Gather --> Final: All settled
  Gather --> Partial: Wait threshold
  Partial --> QuotedFinal: Remainder settled or cutoff
  Acknowledged --> [*]
  Final --> [*]
  QuotedFinal --> [*]
```

```mermaid
stateDiagram-v2
  [*] --> Pending
  Pending --> Working: Start
  Working --> Working: Next sequential step
  Working --> Pending: Superseding revision
  Working --> NeedsInput
  NeedsInput --> Pending: Valid answer
  Working --> Blocked
  Blocked --> Pending: Dependency resolved
  Blocked --> Failed
  Working --> Failed
  Working --> Completed
  Working --> Cancelled: Stop confirmed
  Pending --> Cancelled
  Blocked --> Cancelled
  NeedsInput --> Cancelled
  Completed --> Pending: Revise
  Failed --> Pending: Retry
  Cancelled --> Pending: Restart
```

```mermaid
stateDiagram-v2
  [*] --> Prepared
  Prepared --> Cancelled: Stop before dispatch
  Prepared --> Dispatched: Current authority verified and intent recorded
  Dispatched --> Unknown: Uncertain delivery
  Dispatched --> Succeeded: Confirmed
  Dispatched --> Failed: Confirmed
  Unknown --> Unknown: Inconclusive or awaiting help
  Unknown --> Succeeded: Confirmed applied
  Unknown --> Failed: Confirmed failed
  Unknown --> Prepared: Confirmed never applied and safe to retry
```

An unresolved operation can outlive a superseded plan. Preserve it independently. The panel explains uncertainty even if the original task is no longer running.
