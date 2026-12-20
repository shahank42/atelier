import { AiSettings, DEFAULT_MODEL } from "@atelier/protocol"
import { Clock, Config, Context, Effect, Layer, Option, Schema } from "effect"
import { SqlClient, SqlSchema } from "effect/sql"
import { EventBus } from "../events/bus.ts"

const SettingsRow = Schema.Struct({
  apiKey: Schema.String,
  model: Schema.String
})

export interface ResolvedAiConfig {
  readonly apiKey: string | null
  readonly model: string
}

export interface UpdateAiSettingsInput {
  readonly apiKey?: string | undefined
  readonly clearApiKey?: boolean | undefined
  readonly model?: string | undefined
}

// Gemini ids have no vendor prefix; OpenRouter's always do ("google/gemma-…").
export const isGemini = (model: string) => model.startsWith("gemini-")

const previewKey = (key: string): string => {
  const trimmed = key.trim()
  if (trimmed.length === 0) return ""
  if (trimmed.length <= 8) return "••••"
  return `${trimmed.slice(0, 6)}…${trimmed.slice(-4)}`
}

const toPublic = (resolved: ResolvedAiConfig): AiSettings =>
  new AiSettings({
    model: resolved.model,
    apiKeyConfigured: resolved.apiKey !== null,
    apiKeyPreview: resolved.apiKey === null ? "" : previewKey(resolved.apiKey)
  })

export class AiSettingsStore extends Context.Service<AiSettingsStore, {
  readonly get: Effect.Effect<AiSettings>
  readonly resolve: Effect.Effect<ResolvedAiConfig>
  update(input: UpdateAiSettingsInput): Effect.Effect<AiSettings>
}>()("atelier/AiSettingsStore") {
  static readonly layer = Layer.effect(
    AiSettingsStore,
    Effect.gen(function*() {
      const sql = yield* SqlClient.SqlClient
      const bus = yield* EventBus
      const envApiKey = yield* Config.String("OPENROUTER_API_KEY").pipe(
        Config.withDefault(""),
        Effect.orElseSucceed(() => "")
      )
      const envModel = yield* Config.String("OPENROUTER_MODEL").pipe(
        Config.withDefault(""),
        Effect.orElseSucceed(() => "")
      )

      const geminiKey = yield* Config.String("GEMINI_API_KEY").pipe(
        Config.withDefault(""),
        Effect.orElseSucceed(() => "")
      )

      const readRow = SqlSchema.findOneOption({
        Request: Schema.Void,
        Result: SettingsRow,
        execute: () => sql`SELECT api_key AS apiKey, model FROM ai_settings WHERE id = 1`
      })

      const resolve = Effect.gen(function*() {
        const stored = yield* readRow().pipe(Effect.orDie)
        const storedKey = Option.isSome(stored) ? stored.value.apiKey.trim() : ""
        const storedModel = Option.isSome(stored) ? stored.value.model.trim() : ""
        const effectiveModel = storedModel || envModel.trim() || DEFAULT_MODEL
        // The env key wins over a saved one, so a dev .env always applies.
        const effectiveKey = isGemini(effectiveModel) ? geminiKey.trim() : envApiKey.trim() || storedKey
        return {
          apiKey: effectiveKey.length > 0 ? effectiveKey : null,
          model: effectiveModel
        }
      })

      const get = resolve.pipe(Effect.map(toPublic))

      const update = Effect.fn("AiSettingsStore.update")(function*(input: UpdateAiSettingsInput) {
        const stored = yield* readRow().pipe(Effect.orDie)
        const currentKey = Option.isSome(stored) ? stored.value.apiKey : ""
        const currentModel = Option.isSome(stored) ? stored.value.model : (envModel.trim() || DEFAULT_MODEL)

        const nextKey = input.clearApiKey === true
          ? ""
          : input.apiKey !== undefined
          ? input.apiKey.trim()
          : currentKey
        const nextModel = input.model !== undefined && input.model.trim().length > 0
          ? input.model.trim()
          : currentModel
        const now = yield* Clock.currentTimeMillis

        yield* sql`
          INSERT INTO ai_settings (id, api_key, model, updated_at)
          VALUES (1, ${nextKey}, ${nextModel}, ${now})
          ON CONFLICT(id) DO UPDATE SET
            api_key = excluded.api_key,
            model = excluded.model,
            updated_at = excluded.updated_at
        `.pipe(Effect.orDie)

        const settings = yield* get
        yield* bus.publish({ _tag: "AiSettingsUpdated", settings })
        return settings
      })

      return AiSettingsStore.of({ get, resolve, update })
    })
  )
}
