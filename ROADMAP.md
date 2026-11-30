# Roadmap

> Last updated: 2026-11-22. A living document: it explains the order of work, and GitHub issues track the
> details. The gaps listed here come from [REAPER API coverage](https://ansromanov.github.io/reaper-mcp-rs/api-coverage.html).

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

## 0.1: first release

Make the project easy to install and safe to change. Done, waiting for the first release:

- [x] CI on pull requests and `main`: `cargo fmt`, `clippy -D warnings` and tests on Linux, macOS and Windows;
  `main` accepts changes only through pull requests with passing CI.
- [x] Releases from release pull requests: SemVer from Conventional Commits, `CHANGELOG.md` and release notes
  from git-cliff, archives for Windows, macOS and Linux with the binary, the bridge and the install scripts,
  plus `SHA256SUMS`.
- [x] One-line installers (`install.sh`, `install.ps1`) and `--version`.
- [x] A documentation site (mdBook on GitHub Pages) with a tool reference generated from the code.
- [x] Issue and pull request templates, `CONTRIBUTING.md`, `SECURITY.md`.
- [x] macOS resource directory and `--startup` in `install-bridge.sh`.
- [x] Tests without REAPER: the real Lua bridge against a fake ReaScript API.

## 0.2: everyday editing

What an agent needs between "the project is open" and "the mix can start".

- [x] Transport: play, stop, record, pause, and the play state and position ([#16](https://github.com/ansromanov/reaper-mcp-rs/issues/16)).
- [x] Edit cursor, time selection and loop range ([#16](https://github.com/ansromanov/reaper-mcp-rs/issues/16)).
- [x] Items: split, fades (length and shape), play rate and pitch, the active take ([#17](https://github.com/ansromanov/reaper-mcp-rs/issues/17)).
- [x] Tracks: color, record arm, record input and monitoring ([#18](https://github.com/ansromanov/reaper-mcp-rs/issues/18)).
- [x] Tracks: automation mode, groups and selection ([#22](https://github.com/ansromanov/reaper-mcp-rs/issues/22)).
- [x] Markers and regions: edit and delete a single one, not only add or clear all ([#19](https://github.com/ansromanov/reaper-mcp-rs/issues/19)).
- [x] Undo and redo ([#16](https://github.com/ansromanov/reaper-mcp-rs/issues/16)).

## 0.3: MIDI

MIDI was the least covered area (8 of 75 functions; 22 since [#20](https://github.com/ansromanov/reaper-mcp-rs/issues/20)).

- [x] Edit and delete notes, not only add them.
- [x] CC, pitch bend, program change and aftertouch events, including CC shapes.
- [x] Text, lyric and sysex events.
- [x] Quantize by the project grid or a note value.
- Humanize.

## 0.4: take FX and envelopes

- Take FX through the same tools as track FX (one code path with a target of track or take).
- [x] Take envelopes, and deleting an envelope ([#21](https://github.com/ansromanov/reaper-mcp-rs/issues/21)).
- [x] Automation items ([#21](https://github.com/ansromanov/reaper-mcp-rs/issues/21)).

## Later

- [x] FX containers, parameter modulation and parameter linking ([#25](https://github.com/ansromanov/reaper-mcp-rs/issues/25)); nested containers are not addressed yet.
- [x] Hardware outputs ([#23](https://github.com/ansromanov/reaper-mcp-rs/issues/23)).
- [x] The region render matrix and region-based rendering ([#24](https://github.com/ansromanov/reaper-mcp-rs/issues/24)).
- [x] Time signature changes in the tempo map ([#19](https://github.com/ansromanov/reaper-mcp-rs/issues/19)).
- [x] Take markers and stretch markers ([#17](https://github.com/ansromanov/reaper-mcp-rs/issues/17)).
- Project notes and ExtState, so that an agent can leave notes in the project.
- The plugin version REAPER has actually loaded, not only the one on disk.

## Reliability

These run alongside the versions above.

- Several MCP clients per IPC directory: today two clients share one request file and disturb each other.
- Several REAPER instances.
- Bridge tests for every handler, not only tracks and markers.
- A self-test that runs the project-changing tools in a throwaway project tab and closes it.
