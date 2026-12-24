# Roadmap

> Last updated: 2026-12-24. A living document: it explains the order of work, and GitHub issues track the
> details. The gaps listed here come from [REAPER API coverage](https://cursedway-audio.github.io/reaper-mcp-rs/api-coverage.html).

## Goal

reaper-mcp-rs lets an AI agent work on a real REAPER project the way an engineer does: arrange, edit, route,
mix, automate, render and check the result. Each version below closes the gaps that most often send an agent
to `run_action` or back to the human.

## Non-goals

- **Running Lua sent by the client.** The bridge dispatches a fixed set of handlers, and it stays that way.
- **Control surfaces** (`CSurf_*`). An MCP client is not a control surface.
- **REAPER's UI, themes and docking.** The server changes projects, not the screen layout.
- **Extensions as a requirement.** SWS, js_ReaScriptAPI or ReaImGui may be used when present, but every tool
  must work without them.

## Released

- **0.1** (2026-11-26): CI on Linux, macOS and Windows, releases from release pull requests, one-line
  installers, the documentation site with a generated tool reference, bridge tests against a fake ReaScript API.
- **0.2** (2026-11-30): everyday editing (transport, cursor, time selection, undo, splits, fades, takes,
  stretch and take markers, track color and recording, single markers, time signatures), MIDI editing, take
  envelopes and automation items, automation modes, track groups and selection, hardware outputs, region
  rendering, FX containers, parameter modulation and links ([#16](https://github.com/CursedWay-Audio/reaper-mcp-rs/issues/16)–[#25](https://github.com/CursedWay-Audio/reaper-mcp-rs/issues/25)); end-to-end runs on a realistic
  project and on Cockos sample projects ([#36](https://github.com/CursedWay-Audio/reaper-mcp-rs/issues/36)).

## How a feature is done

Every item below has an issue. It is done when its tests were written first against the fake ReaScript API,
**and** a scenario in `scripts/e2e/` exercises it against a real REAPER with checks on the values it returns
(`scripts/e2e-reaper.sh` passes on a freshly extracted copy), and the reference, the tools guide and the API
coverage tables are updated.

## 0.3: every tool tested on a real REAPER

Every tool now runs against a real REAPER except the three Windows-only ones; this version also closes
the platforms that have never run end to end.

- [x] Every tool runs against a real REAPER, and CI fails when a tool is not covered ([#49](https://github.com/CursedWay-Audio/reaper-mcp-rs/issues/49)).
- [x] The end-to-end scenarios on Windows, the main platform: the Windows-only tools and the PowerShell installers
  ([#48](https://github.com/CursedWay-Audio/reaper-mcp-rs/issues/48)).
- [x] Opening some projects blocks REAPER with a modal window: the server can close it ([#37](https://github.com/CursedWay-Audio/reaper-mcp-rs/issues/37)).
- [x] A project built from real multitrack stems, downloaded by hand ([#50](https://github.com/CursedWay-Audio/reaper-mcp-rs/issues/50)).
- [x] Several MCP clients per IPC directory and several REAPER instances ([#51](https://github.com/CursedWay-Audio/reaper-mcp-rs/issues/51)).

## 0.4: take FX and deeper editing

- [x] Take FX through the same tools as track FX: one code path with a target of track or take ([#52](https://github.com/CursedWay-Audio/reaper-mcp-rs/issues/52)).
- [x] Analyze an item or a track without rendering, through audio accessors and peaks ([#53](https://github.com/CursedWay-Audio/reaper-mcp-rs/issues/53)).
- [x] Project notes and ExtState, so that an agent can leave notes in the project ([#54](https://github.com/CursedWay-Audio/reaper-mcp-rs/issues/54)).
- [x] Nested FX containers ([#55](https://github.com/CursedWay-Audio/reaper-mcp-rs/issues/55)).
- [x] Humanize MIDI ([#56](https://github.com/CursedWay-Audio/reaper-mcp-rs/issues/56)).
- [x] Marker navigation and action discovery (search actions, toggle state) ([#57](https://github.com/CursedWay-Audio/reaper-mcp-rs/issues/57)).

## Next

The versions above and the study of eight other servers (docs/ROADMAP.md) are done. This list comes from work on real projects.

First, faults and gaps that cost an agent its result:

- A render must not save the project ([#235](https://github.com/CursedWay-Audio/reaper-mcp-rs/issues/235)).
- A new Volume envelope must keep the fader ([#236](https://github.com/CursedWay-Audio/reaper-mcp-rs/issues/236)).
- `list_tracks` and `list_fx_params` in pages ([#237](https://github.com/CursedWay-Audio/reaper-mcp-rs/issues/237)).
- Offline media come back online before a render ([#238](https://github.com/CursedWay-Audio/reaper-mcp-rs/issues/238)).
- Read envelope points ([#239](https://github.com/CursedWay-Audio/reaper-mcp-rs/issues/239)).

Then:

- Copy tracks between open projects ([#240](https://github.com/CursedWay-Audio/reaper-mcp-rs/issues/240)); it needs [#239](https://github.com/CursedWay-Audio/reaper-mcp-rs/issues/239).
- The attacks of a single drum as MIDI notes ([#241](https://github.com/CursedWay-Audio/reaper-mcp-rs/issues/241)).
- Check a set of stems before delivery ([#242](https://github.com/CursedWay-Audio/reaper-mcp-rs/issues/242)).
- FLAC, MP3, tail and mono renders with the right file names ([#243](https://github.com/CursedWay-Audio/reaper-mcp-rs/issues/243)).
- The media of a project file, and whether it can move ([#244](https://github.com/CursedWay-Audio/reaper-mcp-rs/issues/244)).
- FX offline state and input FX ([#245](https://github.com/CursedWay-Audio/reaper-mcp-rs/issues/245)).
- Master track visibility ([#246](https://github.com/CursedWay-Audio/reaper-mcp-rs/issues/246)).

## Decided against

- HTTP transport: docs/decisions/0001-no-http-transport.md.
- A model runtime for audio to MIDI: docs/decisions/0002-no-transcription-runtime.md.
