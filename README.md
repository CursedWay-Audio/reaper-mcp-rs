# reaper-mcp-rs

[![CI](https://github.com/CursedWay-Audio/reaper-mcp-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/CursedWay-Audio/reaper-mcp-rs/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/CursedWay-Audio/reaper-mcp-rs?include_prereleases&sort=semver)](https://github.com/CursedWay-Audio/reaper-mcp-rs/releases)
[![Docs](https://img.shields.io/badge/docs-mdBook-blue)](https://cursedway-audio.github.io/reaper-mcp-rs/)
[![License: MIT](https://img.shields.io/badge/license-MIT-green)](LICENSE)

An [MCP](https://modelcontextprotocol.io) server for [REAPER](https://www.reaper.fm), written in
Rust. It lets an AI agent such as Claude Code or Claude Desktop work on a real REAPER project the
way an engineer does: build and route tracks, move media by bars and beats, set FX parameters by
the values the plugin displays, write automation, render stems, and check the result with loudness
and spectrum analysis.

**[Documentation](https://cursedway-audio.github.io/reaper-mcp-rs/)** ·
[Tool reference](https://cursedway-audio.github.io/reaper-mcp-rs/reference.html) ·
[Roadmap](ROADMAP.md) · [Changelog](CHANGELOG.md)

## Status

Early, version 0.x. The 161 tools grew out of real mixing work and are used on real projects, but
argument names can still change between minor versions.

| Platform | State |
|---|---|
| Windows | Main platform, with extra tools for when REAPER hangs |
| Linux | Supported |
| macOS | Builds and passes CI. Used with REAPER on Apple silicon (2026-12-18): `health`, MIDI export, stem and master render work |

## Install

**1. Install the server and the REAPER bridge.**

```sh
# Linux and macOS
curl -fsSL https://raw.githubusercontent.com/CursedWay-Audio/reaper-mcp-rs/main/install.sh | sh
```

```powershell
# Windows (PowerShell)
irm https://raw.githubusercontent.com/CursedWay-Audio/reaper-mcp-rs/main/install.ps1 | iex
```

Set `REAPER_MCP_STARTUP=1` to start the bridge with REAPER. The server sends short usage instructions to every MCP client; `REAPER_MCP_SKILL=1` also installs the recipe skill `skills/reaper-mcp/SKILL.md` for Claude Code (other clients: paste it into the project instructions). Other options, release archives and
building from source: [Installation](https://cursedway-audio.github.io/reaper-mcp-rs/installation.html).

**2. Start the bridge in REAPER** (skip if it starts with REAPER): Actions > Show action list >
New action > Load ReaScript > `Scripts/reaper-mcp/reaper_mcp_bridge.lua`.

**3. Register the server with your MCP client**, using the path the installer printed:

```sh
claude mcp add reaper -- ~/.local/bin/reaper-mcp-rs
```

For Claude Desktop and other clients see
[Connecting an MCP client](https://cursedway-audio.github.io/reaper-mcp-rs/clients.html). Then ask the
agent to call `health`, or to describe the open project.

## What it can do

| Area | Tools |
|---|---|
| Project | open, save, project tabs, notes and ExtState, sample rate, tempo map with time signatures, markers and regions (add, edit, delete), whole-project snapshot, transport, edit cursor, time selection and loop, undo and redo |
| Tracks | create, rename, delete, reorder, folders, fader, pan, mute, solo, phase, color, record arm, input and monitoring, automation mode, groups, selection, multi-output instruments, live peak and hold meters (playback only) |
| FX | add, remove, move, enable, parameters by name and displayed value, presets, pins, FX chains and track templates, containers, LFO and sidechain modulation, parameter links; the same on take FX |
| Routing | sends with channels, mode, level and phase; hardware outputs |
| Items | insert media, move by bars and beats or grid, split, fades, play rate and pitch, takes (including reversing and freezing FX to a new take), glue, stretch and take markers, slip, gain, take pan, channel mode, normalization |
| MIDI | create items and tempo-map click sources; read a track's note map (drum map); add grid-based patterns with explicit MIDI pitches; add, list, change and delete notes; transpose and snap notes to major or natural minor scales; legato, velocity scale and ramp, and overlap removal; write chord progressions from chord names; CC, pitch bend, program, aftertouch, text and sysex events; quantize, humanize; copy items between open projects, export and import .mid files |
| Automation | track, FX parameter and take envelopes, automation items, deleting envelopes |
| Render | project, stems, variants with different mutes, regions (master mix or the region render matrix) |
| Analysis | loudness (LUFS), peaks, crest factor, stereo width and spectrum of WAV files, or of an item or a track without rendering; compare a mix to a reference |

## REAPER API coverage

Measured against the [ReaScript API reference](https://www.reaper.fm/sdk/reascript/reascripthelp.html)
(734 functions without the EEL2, Lua and Python built-ins): the Lua bridge calls 254 of them, about 34%.
The count understates what the tools can do, because REAPER exposes most track, item, take, send and
project properties through a few generic `Get*Info_Value` / `GetSet*Info_String` functions, and
`run_action` reaches any action by its ID. `scripts/check-api-coverage.py` keeps the numbers current.

| Area | Functions used | Covered | Not covered yet |
|---|---|---|---|
| Track FX (`TrackFX_*`) | 24 / 51 | add, remove, move, enable, parameters by value, display value or text, presets, pin mappings, FX chains as `.RfxChain`, FX containers at any depth, parameter modulation (LFO, audio control signal) and parameter links | offline state, record-input FX, MIDI learn |
| Take FX (`TakeFX_*`) | 24 / 43 | the FX tools with `item`: list, add, remove, move, enable, parameters by value, display value or text, presets, pins, FX envelopes, modulation and links | FX chain files and containers on takes, take FX for a take other than the active one |
| Tracks | 26 / 64 | list, create, rename, delete, reorder, folders, fader, pan, mute, solo, live peak and hold meters, phase, master send, channels, templates, color, record arm, record input, monitoring and record mode, automation mode, track groups, selection of tracks and items, project play rate, visibility, height and screen layouts | master track visibility, track UI state |
| Sends and receives | 5 / 15 | list, create, edit (level, pan, channels, mode, mute, phase), remove; hardware outputs the same way | the send UI functions (the `*UI*` variants for control surfaces) |
| Media items and takes | 31 / 57 | list, insert media, move by musical time, position, length, offset, gain, take pan, channel mode, source, delete, normalize, split, fades, play rate and pitch, takes and the active take, take FX (see Take FX) | item lanes, item locks |
| MIDI | 25 / 75 | create grid-based patterns with explicit MIDI pitches; read track note maps (drum map discovery); create MIDI items; copy items between open projects; export and import .mid files; list, add, change and delete notes; transpose and snap notes to scale; legato, velocity scale and ramp, and overlap removal; CC with shapes, pitch bend, program change, channel pressure, poly aftertouch, text, lyric and sysex events; quantize and humanize; list MIDI inputs | MIDI editor actions and lyrics tracks |
| Envelopes | 19 / 40 | volume, pan and FX parameter envelopes on tracks: list, read and write points, activate, delete; take envelopes (Volume, Pan, Mute, Pitch); take FX parameter envelopes; automation items | envelope point editing by index |
| Markers, regions, tempo | 28 / 69 | markers and regions with colors, edit and delete single markers, go to a marker or region, last marker and current region at a time, tempo map with time signature changes, grid, bar and beat conversion, take markers, stretch markers, region render matrix | marker actions such as next and previous marker |
| Project, transport, undo | 30 / 72 | open, save, project tabs, sample rate, length, project notes, title and author, undo blocks around edits, transport (play, stop, pause, record, repeat), edit cursor, time selection and loop, undo and redo | |
| Render and audio | 6 / 28 | render settings, project, stems, variants and regions (master mix or the region render matrix), loudness normalization; analysis of WAV files in Rust; items and tracks read through audio accessors and analysed without rendering | peak files, PCM sources and sinks |
| Actions | 5 / 16 | `run_action` by command ID or named command; search the action list, read and set toggle states | sections other than the main one, shortcuts |
| ExtState and config | 9 / 12 | resource path, version, ExtState and project ExtState | config variables |
| Control surfaces (`CSurf_*`) | 1 / 52 | starting a recording (`CSurf_OnRecord`) | not planned: an MCP client is not a control surface |
| UI, themes, docking, other | 21 / 140 | refresh after edits; window inspection on Windows (without the API) | mostly out of scope for an MCP server |

Extension APIs such as SWS, js_ReaScriptAPI and ReaImGui are not used. The [roadmap](ROADMAP.md) gives
the order in which the gaps get closed.

## How it works

```text
MCP client ──stdio──▶ reaper-mcp-rs ──JSON files──▶ Lua bridge in REAPER ──▶ ReaScript API
```

The server is one Rust binary. The bridge is a Lua ReaScript inside REAPER, so REAPER stays the
only process that calls its own API. They exchange JSON files in a local directory, and the bridge
runs a fixed set of handlers: it never executes code sent by the client.

## Security

The server lets an agent change and render your projects, open and save files, and run any REAPER
action (`run_action`). Back up your projects, and connect it only to clients and agents you trust.
`REAPER_MCP_ALLOWED_PATHS`, `REAPER_MCP_READ_ONLY=1` and `REAPER_MCP_ALLOW_ACTIONS=0` narrow that
down: a path allow-list, a read-only tool set and no actions.
See [Security](https://cursedway-audio.github.io/reaper-mcp-rs/security.html) and
[SECURITY.md](SECURITY.md).

## Contributing

Issues and pull requests are welcome; see [CONTRIBUTING.md](CONTRIBUTING.md) and
[Development](https://cursedway-audio.github.io/reaper-mcp-rs/development.html).

## License

[MIT](LICENSE). The Lua JSON module is vendored from [rxi/json.lua](https://github.com/rxi/json.lua)
under MIT (`lua/vendor/json.LICENSE`).

Unofficial: not affiliated with or endorsed by Cockos. REAPER is a trademark of Cockos
Incorporated.
