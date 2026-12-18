# lua

See shared rules and commands in the [project guide](../.agents/guide.md).

- `lua/` — the ReaScript bridge that runs inside REAPER (`reaper_mcp_bridge.lua` loop, `reaper_mcp_handlers.lua` loader, `handlers/` one file per area).

- Set `REAPER_MCP_REQUIRE_LUA=1` so the bridge tests fail instead of skipping when Lua is missing.

Use the verification commands in the linked guide.
