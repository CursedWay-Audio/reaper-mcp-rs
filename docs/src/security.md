# Security

reaper-mcp-rs gives an AI agent real control over REAPER. Treat connecting it like giving someone
your keyboard while REAPER is in front.

## What the agent can do

- Change any open project: tracks, routing, FX, items, automation. Edits run inside undo blocks,
  so they can be undone, but an agent can make many changes quickly.
- Open, save, render and close projects, and write files where REAPER can (renders, templates,
  FX chains, `.mid` files from `export_midi_item`).
- Read files it is given a path to (`analyze_audio`, `insert_media`, `import_fx_chain`, `import_midi`).
- Run any REAPER action with `run_action`, including actions from extensions and custom scripts
  you have installed.

## What it cannot do

- Run code it sends: the bridge dispatches a fixed set of handlers and never evaluates Lua from the
  client.
- Reach the network: the server talks only to its MCP client over stdio and to the bridge through
  local files.

## Limiting what the agent can do

Three variables in the server's environment narrow what a client can do. The server checks them
before a call reaches REAPER, so a client cannot get around them, and `health` reports them under
`access`.

| Variable | Effect |
|---|---|
| `REAPER_MCP_ALLOWED_PATHS` | Every path argument (projects to open or save, media, `.mid` and `.RfxChain` files, render and template directories, files to analyse) must resolve inside one of these directories, separated like `PATH` (`:` on Linux and macOS, `;` on Windows). Symlinks are followed, so a link inside the list that points outside is refused. A path must be absolute and may not contain `..`; a file that does not exist yet is checked by its deepest existing folder. Render file names and patterns may not climb out of their directory. A listed directory that does not exist allows nothing and shows under `missing_allowed_paths` in `health`. |
| `REAPER_MCP_READ_ONLY=1` | Only tools that change nothing are offered: lists, reads, `project_snapshot`, analysis and `health`. `batch` stays, but only with such calls. Every other tool is hidden from the tool list and refused. |
| `REAPER_MCP_ALLOW_ACTIONS=0` | `run_action` and `set_action_state` are hidden and refused, also inside `batch`. |

For example, in an MCP client configuration:

```json
"env": {
  "REAPER_MCP_ALLOWED_PATHS": "/home/me/Music/projects:/home/me/Music/renders",
  "REAPER_MCP_ALLOW_ACTIONS": "0"
}
```

What these do not cover: REAPER itself still reads the media and plugins a project already uses,
and a render without a directory argument (for example one started through an action) writes where
the project's render settings say. With `REAPER_MCP_ALLOW_ACTIONS=0` the agent cannot start one.

The pause switch of the [call log window](tools.md#the-call-log-window) stops the bridge from
running changes while you look. It is the `paused` file in the IPC directory, so a program with
access to your files can remove it; to restrict an agent use `REAPER_MCP_READ_ONLY`.

## Recommendations

- Back up projects before letting an agent work on them, or work on a copy.
- Connect the server only to MCP clients and agents you trust, and keep tool approval on in the
  client for project-changing tools if you are unsure.
- The IPC directory is a plain local directory: any program running as your user can write
  requests to it. Do not point `REAPER_MCP_DIR` at a shared or network location.

## Reporting a vulnerability

Please report security problems privately through
[GitHub security advisories](https://github.com/CursedWay-Audio/reaper-mcp-rs/security/advisories/new)
rather than in a public issue.
