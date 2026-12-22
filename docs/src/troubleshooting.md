# Troubleshooting

## "bridge heartbeat missing" or `connected: false`

The bridge is not running, or the server and the bridge use different IPC directories.

1. Start `reaper_mcp_bridge.lua` from REAPER's action list, or install it with the startup option
   ([Installation](installation.md#start-the-bridge-in-reaper)).
2. Compare `ipc_directory` in the `health` result with REAPER's resource directory
   (**Options > Show REAPER resource path**). If you set `REAPER_MCP_DIR`, set it for both.

## "heartbeat is stale"

REAPER is busy (loading a project, rendering, a modal dialog) or its Lua thread is stuck. Wait for
the operation to finish and close any open dialog. On Windows, `inspect_reaper_windows` shows which
dialogs are open and whether the main window responds, and `restart_bridge` loads the bridge again.

## "REAPER stopped responding during …"

A modal window in REAPER is waiting for a click, and REAPER does nothing else until it gets one.
Opening an old project, or one from a newer REAPER, can show a "Project Load Warning"; a project
that shows its notes on load opens "Project Settings". Close the window in REAPER, or set
`REAPER_MCP_CLOSE_DIALOGS=1` so that the server closes these windows itself
([Configuration](configuration.md#blocking-windows)). On Windows, `inspect_reaper_windows` lists any
window and `close_reaper_fx_windows` with its title closes it.

## "REAPER command … timed out"

The command took longer than its timeout ([Configuration](configuration.md#timeouts)). For
renders, pass a larger `timeout_seconds`. The command may still finish in REAPER; check with a
read tool before retrying.

## A render writes `NAME-001.wav`

REAPER never overwrites a file. The render tools delete the files they are about to write first;
with `overwrite: false`, or when an old file is locked, REAPER adds a number. Use
`set_media_offline` to make REAPER let go of a file it plays.

## A plugin update does not show

REAPER keeps the old plugin library loaded until it restarts. `list_plugins` shows the version on
disk.

## "another MCP client is using this REAPER"

Several clients take turns on one REAPER, and another one held it for longer than this command's
timeout, usually during a render. Retry when it is done, or give each REAPER instance its own
`REAPER_MCP_DIR` ([Configuration](configuration.md#several-agents-and-several-reaper-instances)).

## Reporting a bug

Open an [issue](https://github.com/CursedWay-Audio/reaper-mcp-rs/issues/new/choose) with the
`reaper-mcp-rs --version` output, your OS, REAPER version, the tool call and its result.
