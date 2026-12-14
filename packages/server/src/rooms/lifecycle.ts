import type { RoomStatus } from "@atelier/protocol"
import { Machine } from "@typeonce/effect-machine"
import { Effect, Option } from "effect"

const States = Machine.state({ states: { Ready: {}, Working: {} } })

export const LifecycleEvent = Machine.events({ Send: {}, Reply: {} })
export type LifecycleEvent = ReturnType<typeof LifecycleEvent.Send | typeof LifecycleEvent.Reply>

const RoomLifecycle = Machine.make({ root: States, events: LifecycleEvent }).handle({
  initial: { target: "Ready" },
  states: {
    Ready: { on: { Send: { target: "Working" } } },
    Working: { on: { Reply: { target: "Ready" } } }
  }
})

const planInitial = () => Machine.planInitial(RoomLifecycle)
type Snapshot = Effect.Success<ReturnType<typeof planInitial>>["state"]

export interface Lifecycle {
  readonly encoded: string
  readonly status: RoomStatus
}

const toLifecycle = (snapshot: Snapshot) =>
  Machine.encodeSnapshot(RoomLifecycle, snapshot).pipe(
    Effect.map((encoded): Lifecycle => ({
      encoded: JSON.stringify(encoded),
      status: snapshot.state.path === "Working" ? "working" : "ready"
    }))
  )

export const initialLifecycle = planInitial().pipe(Effect.flatMap((plan) => toLifecycle(plan.state)), Effect.orDie)

export const decodeLifecycle = (encoded: string) =>
  Machine.decodeSnapshot(RoomLifecycle, JSON.parse(encoded)).pipe(Effect.flatMap(toLifecycle), Effect.orDie)

export const advance = Effect.fnUntraced(function*(encoded: string, event: LifecycleEvent) {
  const snapshot = yield* Machine.decodeSnapshot(RoomLifecycle, JSON.parse(encoded))
  if (!(yield* Machine.can(RoomLifecycle, snapshot, event))) return Option.none<Lifecycle>()
  const planned = yield* Machine.plan(RoomLifecycle, snapshot, event)
  return Option.some(yield* toLifecycle(planned.next))
}, Effect.orDie)
