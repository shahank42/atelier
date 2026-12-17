import { HttpApi } from "effect/http-api"
import { AiSettingsGroup, SubagentsGroup } from "./ai.ts"
import { CloudGroup } from "./cloud.ts"
import { EventsGroup } from "./events.ts"
import { FrontDeskGroup } from "./front-desk.ts"
import { HealthGroup } from "./health.ts"
import { RoomsGroup } from "./rooms.ts"

export * from "./ai.ts"
export * from "./cloud.ts"
export * from "./events.ts"
export * from "./front-desk.ts"
export * from "./health.ts"
export * from "./rooms.ts"

export class AtelierApi extends HttpApi.make("atelier")
  .add(HealthGroup)
  .add(EventsGroup)
  .add(RoomsGroup)
  .add(FrontDeskGroup)
  .add(SubagentsGroup)
  .add(AiSettingsGroup)
  .add(CloudGroup)
{}
