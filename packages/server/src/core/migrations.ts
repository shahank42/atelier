import { aiSettingsMigration, subagentsMigration } from "../ai/table.ts"
import { cloudLinkMigration } from "../cloud/table.ts"
import { messagesMigration } from "../front-desk/table.ts"
import { roomPinnedMigration, roomPurposeMigration, roomsMigration } from "../rooms/table.ts"

/** Every schema change, in order. The server and the model tests both build their database from it. */
export const migrations = {
  "0001_rooms": roomsMigration,
  "0002_messages": messagesMigration,
  "0003_room_purpose": roomPurposeMigration,
  "0004_room_pinned": roomPinnedMigration,
  "0005_cloud_link": cloudLinkMigration,
  "0006_ai_settings": aiSettingsMigration,
  "0007_subagents": subagentsMigration
}
