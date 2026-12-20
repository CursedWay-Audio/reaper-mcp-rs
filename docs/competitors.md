# Other REAPER MCP servers

> Studied 2026-12-20 from the public repositories (READMEs, file trees, GitHub metadata). Ideas only:
> no code was copied, and none may be. The roadmap that follows from this study is in
> [ROADMAP.md](ROADMAP.md). Numbers are what each project states about itself, not what we measured.

## Summary

| Project | Stars | Licence | Last push | Language | Link to REAPER | Tools |
|---|---|---|---|---|---|---|
| [bonfire-systems/reaper-mcp](https://github.com/bonfire-systems/reaper-mcp) | 219 | MIT | 2026-10 | Python | python-reapy "distant API" | 61 |
| [xDarkzx/Reaper-MCP](https://github.com/xDarkzx/Reaper-MCP) | 159 | Apache-2.0 | 2026-12 | Python | file IPC, Lua bridge, static dispatch | 181 |
| [TwelveTake-Studios/reaper-mcp](https://github.com/TwelveTake-Studios/reaper-mcp) | 147 | MIT | 2026-12 | Python | file IPC, Lua bridge, JSFX analyzer | about 210 |
| [dschuler36/reaper-mcp-server](https://github.com/dschuler36/reaper-mcp-server) | 139 | MIT | 2026-10 | Python | none: parses `.RPP` files | 4, read only |
| [shiehn/total-reaper-mcp](https://github.com/shiehn/total-reaper-mcp) | 93 | MIT | 2026-08 | Python | file IPC, Lua bridge | 600+ in profiles |
| [wegitor/reaper-reapy-mcp](https://github.com/wegitor/reaper-reapy-mcp) | 92 | MIT | 2026-07 | Python | python-reapy | about 45 |
| [mthines/reaper-mcp](https://github.com/mthines/reaper-mcp) | 53 | MIT | 2026-12 | TypeScript | file IPC, Lua bridge, JSFX meters, web page | 130+ (190 schemas) |
| [wretcher207/reaper-daemon](https://github.com/wretcher207/reaper-daemon) | 51 | MIT | 2026-12 | Python + Lua | file IPC, Lua bridge | about 40 commands |
| **reaper-mcp-rs** (ours) | 1 | MIT | 2026-12 | Rust + Lua | file IPC, Lua bridge, fixed handlers | 128 |

Stars say little about quality: the three oldest repositories have the most stars and the least recent
work. Two designs exist. python-reapy (bonfire, wegitor) needs REAPER's Python and an enabled network
API, and is the least maintained. Everyone else, including us, converged on a Lua script inside REAPER
that exchanges JSON files with the server.

## Per project

### bonfire-systems/reaper-mcp

- **Link:** python-reapy; REAPER must run a script that enables the distant API.
- **Tools:** project, tracks, track templates (`.RTrackTemplate` insert), MIDI (`create_chord_progression`,
  `create_drum_pattern`), FX with presets, mixing, render (project, stems, time selection, regions),
  mastering (`apply_mastering_chain`, `apply_limiter`, `normalize_project`), analysis (loudness, dynamics,
  spectrum, stereo field, transients, clipping).
- **Not in ours:** chord and drum pattern generators; a one-call mastering chain; transient and clipping detection.
- **Quality:** about 47 test-related files, no CI workflow, 4 releases, last push 2026-10, no security notes.
  Needs REAPER 7 and Python 3.10.

### xDarkzx/Reaper-MCP

- **Link:** file IPC with a lock file and heartbeat; static Lua dispatch (no `load`), conservative per-call limits.
- **Tools:** 181 in 26 modules: transport, tracks, templates, project, items, takes, MIDI, quantize and
  humanize, markers, tempo map, envelopes, selection, sends, FX and FX inventory, `engine_mix` /
  `engine_master` / `engine_fix_mix` with 35 genre style profiles, sidechain, bus pipelines, composition
  helpers, patterns, loop library, vocal chops (split at transients, pitch, reverse, arrange to chord
  tones), seven audio-analysis tools (QC by region), `script_run`.
- **Unique:** **tool profiles** (`REAPER_MCP_PROFILE`: full, composition, mixing, analysis, minimal) because
  small models truncate long tool lists; genre mix and master engines; a vocal-chop pipeline; a loop
  library scan with BPM detection; MCP instructions injected from a markdown file.
- **Quality:** 53 test files, 2 workflows, 19 releases, 9 contributors, SECURITY.md, Apache-2.0, version 0.8.
  `script_run` runs scripts, so the "no eval" claim covers the bridge only.

### TwelveTake-Studios/reaper-mcp

- **Link:** file IPC to `reaper_mcp_bridge.lua`; a JSFX analyzer; installs through ReaPack, `uvx`, Nix and
  the MCP registry; version 1.15.
- **Tools (about 210):** 26 track, 23 FX, 5 ReaEQ band tools, 11 take FX, 8 comping (`explode_takes`,
  `crop_to_active_take`, `select_comp_lane`), 11 routing (sidechain helpers), transport, project, 8 + 14 +
  10 MIDI (transpose, snap to scale, legato, strum, velocity ramps, CC and pitch-bend ramps), 23 audio item
  tools (glue, reverse, `render_item_fx`, `remove_silence`), markers and regions, track and FX parameter
  envelopes, selection and undo, `measure_loudness` / `measure_spectrum` / `find_silence`, mixing helpers
  (`add_mastering_chain`, `add_parallel_compression`), `run_action`, `get_track_fx_chunk`.
- **Unique:** **security switches**: `REAPER_MCP_ALLOWED_PATHS` (every tool refused unless the project is
  inside the folders; symlinks followed), `REAPER_MCP_ALLOW_ACTIONS`, `REAPER_MCP_DISABLED_TOOLS`;
  **section-aware work** (markers and regions named Verse, Chorus drive mixing and measurement);
  loudness checked against broadcaster reference signals; each change is one named undo step;
  "never sends recordings to the assistant".
- **Quality:** the strongest of the field: 45 test files, "460 checks in REAPER 7.86" per release, 3
  workflows, 30 releases, ReaPack and registry listings. Two contributors.

### dschuler36/reaper-mcp-server

- **Link:** none. It parses `.RPP` files from a directory and decodes audio files.
- **Tools:** `find_reaper_projects`, `parse_reaper_project`, `list_installed_fx` (reads the plugin cache),
  `analyze_audio_files` (levels, spectrum, stereo, LUFS, true peak; each item over the region it plays;
  labelled `signal_stage: pre-fx`).
- **Unique:** works with REAPER closed; read-only by design; honest labelling of what the numbers mean.
- **Quality:** 10 test files, no CI, no releases, no changes since 2026-10. A small, careful tool.

### shiehn/total-reaper-mcp

- **Link:** file IPC with a Lua bridge; a socket bridge exists but has no server.
- **Tools:** "100% ReaScript coverage": 600+ generated tools grouped in profiles; the default profile has
  a natural-language DSL (15 tools) plus essentials (53).
- **Unique:** profiles by LLM limits (128-tool caps); a DSL layer that resolves names ("the vocal track")
  to indexes.
- **Quality:** 87 test files but the README says some tests "may fail"; a virtual environment is committed;
  no releases, no CI, no SECURITY.md; macOS first; last push 2026-08. Mass-generated tools trade quality for coverage.

### wegitor/reaper-reapy-mcp

- **Link:** python-reapy.
- **Tools:** about 45: tracks, FX, tempo and time signature, markers and regions, render, master track,
  MIDI notes, audio items; positions as seconds or `measure:beat`.
- **Unique:** HTTP mode for the MCP server.
- **Quality:** one contributor, 22 test files, one release, downloads a sample file from a university web
  server for its tests. Last push 2026-07.

### mthines/reaper-mcp

- **Link:** `Claude Code ⇄ MCP server (TypeScript) ⇄ file IPC ⇄ Lua bridge ⇄ ReaScript + JSFX meters`.
  A bridge window (web page) shows every call.
- **Tools:** 130+ in about 45 modules, including snapshots, `mixcheck`, `spectrum`, `transients`, `pitch`,
  `align`, `structure`, `voice-sketch`, `plugin-build` (it writes JSFX plugins), `plugin-research`.
- **Unique:** measure, change, measure again as the working model; snapshots before and after each mix
  task for A/B; read-only switch and pause button; nine skills (`/mixer`, `/critique` that changes
  nothing, `/mastering`, `/teach`); a plugin knowledge base (LoreKit) with user lessons; extensions per
  plugin; genre loudness targets. The cost is large: 190 tool schemas take about 51k tokens (by its own FAQ).
- **Quality:** 254 test-related files, 4 workflows, 30 releases, 5 contributors, MIT. **Sends pseudonymous
  usage telemetry by default** (asks at setup). Only Claude Code is tested.

### wretcher207/reaper-daemon

- **Link:** the protocol is "drop a JSON file in a folder"; a Lua script runs it. A plain-Python stdio MCP
  server wraps the same files, no dependencies; works from any agent that can write files.
- **Tools:** discovery (`scan_fx` dumps every plugin and parameter), `set_fx_param` with formatted values
  (`"-16.00 dB"`), `batch` in one undo block, post-FX capture, drum tools (grid, `count_grid`, 89 grooves,
  `discover_drum_map`), parts (`insert_riff`, `cut_band`, `humanize_take`, `song_plan`), closed loop
  (`verify_change`, `tune_param`), drum transcription from audio, `run_script` (Lua; off by default).
- **Unique:** the closed loop (measure a mutation before and after, search a parameter until a measured
  target is met); `dry_run` and risk gating on commands; disk writes and rendering are off until
  allowed; seven composing skills, a Claude plugin and a `.mcpb` bundle; "styles" separate taste from the bridge.
- **Quality:** 86 test files, 1 workflow, 11 releases, MIT. Measuring needs SWS and NumPy. Runs Lua on
  request behind a switch.

## Capability matrix

Legend: ✓ present, ◐ partial, ✗ absent, — not applicable. Judged from the documentation, not by running
the other servers.

| Capability | Ours | bonfire | xDarkzx | TwelveTake | dschuler | total | reapy | mthines | daemon |
|---|---|---|---|---|---|---|---|---|---|
| Works with REAPER closed (read `.RPP`) | ✗ | ✗ | ✗ | ✗ | ✓ | ✗ | ✗ | ✗ | ✗ |
| Tracks, folders, routing, sends | ✓ | ✓ | ✓ | ✓ | read | ✓ | ◐ | ✓ | ◐ |
| FX parameters by displayed value | ✓ | ✗ | ◐ | ◐ | — | ◐ | ✗ | ◐ | ✓ |
| FX chains, templates, presets | ✓ | ◐ | ✓ | ✓ | ✗ | ✓ | ✗ | ✓ | ◐ |
| FX containers, pins, modulation, links | ✓ | ✗ | ◐ | ✗ | ✗ | ◐ | ✗ | ✗ | ✗ |
| Take FX | ✓ | ✗ | ✗ | ✓ | ✗ | ◐ | ✗ | ✗ | ✗ |
| Automation, automation items | ✓ | ◐ | ◐ | ◐ | ✗ | ✓ | ✗ | ✓ | ✓ |
| MIDI notes, CC, pitch bend, sysex | ✓ | ◐ | ✓ | ✓ | ✗ | ✓ | ◐ | ✓ | ◐ |
| MIDI quantize, humanize | ✓ | ✗ | ✓ | ✓ | ✗ | ✓ | ✗ | ✓ | ✓ |
| MIDI transpose, scale snap, legato, strum | ✗ | ✗ | ◐ | ✓ | ✗ | ✓ | ✗ | ◐ | ✓ |
| Chord and drum pattern generators | ✗ | ✓ | ✓ | ◐ | ✗ | ✓ | ✗ | ◐ | ✓ |
| Tab or chart to MIDI | ✗ | ✗ | ✗ | ✗ | ✗ | ✗ | ✗ | ✗ | ◐ |
| Split, fades, stretch, take markers | ✓ | ◐ | ✓ | ✓ | ✗ | ✓ | ◐ | ✓ | ◐ |
| Glue, reverse, freeze item FX | ✗ | ✗ | ◐ | ✓ | ✗ | ✓ | ✗ | ✗ | ✗ |
| Takes, comp lanes | ◐ | ✗ | ✓ | ✓ | ✗ | ✓ | ✗ | ✓ | ✗ |
| Markers, regions, tempo map | ✓ | ◐ | ✓ | ✓ | ✗ | ✓ | ◐ | ✓ | ✓ |
| Render project, stems, regions | ✓ | ✓ | ✓ | ✓ | ✗ | ✓ | ◐ | ✓ | ◐ |
| Render safety (silent output, offline, busy) | ✓ | ✗ | ✗ | ◐ | — | ✗ | ✗ | ✗ | ◐ |
| Loudness, true peak, spectrum, stereo | ✓ | ✓ | ✓ | ✓ | ✓ | ◐ | ✗ | ✓ | ✓ |
| Analysis without rendering | ✓ | ✗ | ✗ | ✓ | ◐ | ✗ | ✗ | ✓ | ✗ |
| Per-section measurement | ✗ | ✗ | ◐ | ✓ | ✗ | ✗ | ✗ | ◐ | ✗ |
| Silence and transient detection | ✗ | ✓ | ✓ | ✓ | ✗ | ✗ | ✗ | ✓ | ✗ |
| Before/after proof, parameter search | ◐ | ✗ | ✗ | ✗ | ✗ | ✗ | ✗ | ✓ | ✓ |
| Mix snapshots (A/B) | ◐ | ✗ | ✗ | ✗ | ✗ | ✗ | ✗ | ✓ | ✗ |
| Genre mix and master engines | ✗ | ◐ | ✓ | ◐ | ✗ | ◐ | ✗ | ✓ | ◐ |
| Record setup, click track | ◐ | ◐ | ✗ | ✓ | ✗ | ◐ | ✗ | ◐ | ✗ |
| Live peak meters | ✗ | ✗ | ✗ | ✓ | ✗ | ✗ | ✗ | ✓ | ✗ |
| Tool profiles, disable list | ✗ | ✗ | ✓ | ✓ | ✗ | ✓ | ✗ | ✗ | ✗ |
| Path allow-list, read-only mode | ✗ | ✗ | ✗ | ✓ | ✓ | ✗ | ✗ | ✓ | ◐ |
| Runs client code (a risk) | no | no | `script_run` | no | no | broad | no | no | `run_script`, off |
| Several clients, several REAPER instances | ✓ | ✗ | ◐ | ✗ | — | ✗ | ✗ | ◐ | ✗ |
| Blocking-dialog handling | ✓ | ✗ | ✗ | ✗ | — | ✗ | ✗ | ◐ | ◐ |
| Agent instructions shipped | ✓ | ✗ | ✓ | ◐ | ✗ | ◐ | ✗ | ✓ | ✓ |
| Real-REAPER tests, every tool covered | ✓ | ✗ | ✗ | ✓ | — | ✗ | ✗ | ◐ | ◐ |
| Release automation, one binary | ✓ | ✗ | ✗ | ◐ | ✗ | ✗ | ✗ | ◐ | ◐ |
| ReaPack, registry, bundle | ✗ | ✗ | ◐ | ✓ | ✗ | ✗ | ✗ | ◐ | ✓ |
| Linux, macOS, Windows tested | ◐ | ✗ | ◐ | ✓ | ✗ | ✗ | ◐ | ◐ | ✓ |

## Where we are better

- **Depth of the REAPER surface.** Nested FX containers, parameter modulation and links, FX pin mappings,
  take FX, automation items, stretch and take markers, the region render matrix, hardware outputs,
  tempo maps with time signatures, track groups. No competitor covers more than a few of these.
- **Safe by construction.** The bridge runs a fixed set of handlers and never evaluates client code. Two
  competitors run scripts on request and one generates 600 tools.
- **Behaviour on a real machine.** Render warnings on silent output and offline media; `busy` versus
  frozen; modal windows closed on request; several MCP clients taking turns; several REAPER instances.
- **Tests.** Every tool runs against a real REAPER and CI fails when one does not; the fake ReaScript API
  covers the rest. Only TwelveTake-Studios reports the same discipline.
- **One static binary,** installers for three platforms and automatic release pull requests; the others
  need Python or Node and a virtual environment.
- **Honest limits.** A written API coverage table and non-goals.

## Where we are behind

Tool-count control and security switches (they cost the agent tokens and give the user no brake), musical
helpers (MIDI theory edits, patterns, tabs), per-section measurement, silence and transient work, the
measure-change-measure loop, item glue and reverse, distribution (ReaPack, registry), and the ability to
read a project when REAPER is closed. See [ROADMAP.md](ROADMAP.md).

## What we leave alone

- Running client Lua (daemon `run_script`, xDarkzx `script_run`): our non-goal.
- Default usage telemetry (mthines): never.
- A built-in "AI mix engineer" with genre presets in code (xDarkzx, mthines): the agent decides; we may
  ship numbers as data for the skill.
- Mass-generated wrappers of every ReaScript function (total-reaper-mcp).
