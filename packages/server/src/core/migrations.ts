import { briefMigration } from "../tasks/brief.ts"
import { dependencyMigration } from "../tasks/dependencies.ts"
import { decisionsMigration } from "../decisions/decisions.ts"
import { aiRequestsMigration, aiSettingsMigration, subagentsMigration, tasksMigration } from "../ai/table.ts"
import { cloudLinkMigration } from "../cloud/table.ts"
import { skillsMigration } from "../skills/skills.ts"
import { messagesMigration, repliesMigration } from "../front-desk/table.ts"
import { preferencesMigration } from "../front-desk/preferences.ts"
import { roomPinnedMigration, roomPurposeMigration, roomsMigration } from "../rooms/table.ts"

/** Every schema change, in order. The server and the model tests both build their database from it. */
export const migrations = {
  "0001_rooms": roomsMigration,
  "0002_messages": messagesMigration,
  "0003_room_purpose": roomPurposeMigration,
  "0004_room_pinned": roomPinnedMigration,
  "0005_cloud_link": cloudLinkMigration,
  "0006_ai_settings": aiSettingsMigration,
  "0007_subagents": subagentsMigration,
  "0008_tasks": tasksMigration,
  "0009_replies": repliesMigration,
  "0010_operations": decisionsMigration,
  "0011_dependencies": dependencyMigration,
  "0012_task_briefs": briefMigration,
  "0013_ai_requests": aiRequestsMigration,
  "0014_skills": skillsMigration,
  "0015_preferences": preferencesMigration
}
