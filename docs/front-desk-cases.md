# Front Desk acceptance examples

| Action | Expected result |
| --- | --- |
| Sign in on another device | The same rooms are available. |
| Use another account with a known room ID | Reading and sending fail. |
| Retry a message with the same request ID | Only one copy is stored. |
| Send a different message while the room is working | The active turn keeps its place. |
| Finish a stale turn | The current turn stays active. |
| Save a skill in a room | The next turn can read it by name in that room. |
| Register an MCP server with one allowed tool | Other tools from that server stay hidden. |

Run `bun run test:convex` for isolated checks. The [development smoke test](../README.md) uses two desktop profiles.
