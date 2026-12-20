# Roadmap from the competitor study

> 2026-12-20. This file orders the work that competitors.md found. The version plan
> and the non-goals stay in ../ROADMAP.md; each item here has an issue, and the issue is
> the place for details. Priority follows our own work: mixing, rendering, MIDI, tabs, recording
> samples and automating projects.

A feature is done as the main roadmap says: tests first, a real-REAPER scenario, documentation.

## High

| # | Item | Why it matters for us | Seen in |
|---|---|---|---|
| #151 | Tool profiles and a disable list | 128 tool schemas cost tokens in every session; some clients cap the count. Projects: automation | P2, P5, P3 |
| #152 | Path allow-list, read-only mode, `run_action` switch | The agent can write and render anywhere today; a brake makes it safe to leave running on projects | P3, P7, P8 |
| #153 | Loudness and spectrum by song section | Mixing and mastering are decided per verse and chorus | P3 |
| #154 | Find silence, strip silence, split at transients | Sample recording: cut a take into hits | P3, P2 |
| #155 | MIDI theory edits (transpose, snap to scale, legato, strum, velocity ramps) | MIDI edits in one call instead of rewriting notes | P3, P2 |
| #156 | Chord chart and ASCII tab to MIDI | Tabs. Nobody reads ASCII tab, so this is where we can lead | P8 (charts only) |
| #157 | Sample-recording workflow: click from the tempo map, takes to comp lanes | Recording samples | P3 |

## Medium

| # | Item | Why |
|---|---|---|
| #158 | Measured before/after of a change, parameter search | Stops the agent claiming a move worked (P8, P7) |
| #159 | Mixer snapshots with restore and diff | Safe A/B of a mix (P7) |
| #160 | Item duplicate, glue, reverse, freeze FX | Editing gaps (P3) |
| #161 | Read a project file without REAPER running | Batch review of old projects (P4) |
| #162 | MIDI pattern generators and drum map discovery | Drums and chords (P1, P8, P2) |
| #163 | Genre and platform loudness targets as data | Mix and master starting points without code per genre (P7, P2) |
| #164 | ReaPack package, MCP registry entry, extension bundle | Install without a terminal (P3, P8) |
| #165 | EQ band helper for ReaEQ | Less guessing of parameter layouts (P3) |

## Low

| # | Item | Why it waits |
|---|---|---|
| #166 | Live track meters | Only meaningful during playback |
| #167 | A call log window inside REAPER | Trust, not capability; related to #128 |
| #168 | Audio to MIDI transcription, optional runtime | Needs a second runtime; decide first |
| #169 | Streamable HTTP transport | Wider attack surface; decide first |

Open work that this study did not change: #128
progress for long calls, #50 a project built from real
multitrack stems, #148 the flaky Windows dialog test.

## Order

1. **Safety and size first** (#151, #152): cheap, they change how every later tool is used, and they
   answer the biggest weakness the study found.
2. **Measure by section, then edit by section** (#153, then #154, #160): the mixing and rendering path.
3. **MIDI and tabs** (#155, #156, #162): MIDI edits first because the tab importer reuses them.
4. **Recording** (#157) with #154.
5. **Proof and rollback** (#158, #159) once the measuring tools are by section.
6. **Reach** (#164, #161, #163) when the tool set is stable.

## What we keep

Fixed handlers and no client code, tests on a real REAPER for every tool, the depth of FX, automation and
routing, render safety, and several clients and REAPER instances. The competitors have no answer to these;
they are the reason to choose this server, so no item above may weaken them.

## Not taken from the study

Client-sent Lua, default telemetry, genre mix engines in code and wrappers generated from the whole API.
Reasons are in competitors.md.
