# REAPER API coverage

Measured against the [ReaScript API reference](https://www.reaper.fm/sdk/reascript/reascripthelp.html)
(734 functions, not counting the EEL2, Lua and Python built-ins); counts are checked by
`scripts/check-api-coverage.py` in CI. The Lua bridge calls 259 of them, about 35%. The function count understates what the tools can do: REAPER exposes most track, item, take,
send and project properties through a few generic `Get*Info_Value` / `GetSet*Info_String` functions, and
`run_action` reaches any action by its ID. Audio analysis reads rendered WAV files in Rust and needs no API
calls at all.

| Area | Functions used | Covered | Not covered yet |
|---|---|---|---|
| Track FX (`TrackFX_*`) | 27 / 51 | add, remove, move, enable, parameters by value, display value or text, presets, pin mappings, FX chains as `.RfxChain`, FX containers at any depth, parameter modulation (LFO, audio control signal) and parameter links, offline state, record-input FX | MIDI learn |
| Take FX (`TakeFX_*`) | 26 / 43 | the FX tools with `item`: list, add, remove, move, enable, parameters by value, display value or text, presets, pins, FX envelopes, modulation and links | FX chain files and containers on takes, take FX for a take other than the active one |
| Tracks | 26 / 64 | list, create, rename, delete, reorder, folders, fader, pan, mute, solo, live peak and hold meters, phase, master send, channels, templates, color, record arm, record input, monitoring and record mode, automation mode, track groups, selection of tracks and items, project play rate, visibility, height and screen layouts | master track visibility, track UI state |
| Sends and receives | 5 / 15 | list, create, edit (level, pan, channels, mode, mute, phase), remove; hardware outputs the same way | the send UI functions (the `*UI*` variants for control surfaces) |
| Media items and takes | 31 / 57 | list, insert media, move by musical time, position, length, offset, gain, take pan, channel mode, source, delete, normalize, split, fades, play rate and pitch, takes and the active take, take FX (see Take FX) | item lanes, item locks |
| MIDI | 25 / 75 | create grid-based patterns with explicit MIDI pitches; read track note maps (drum map discovery); create MIDI items; copy items between open projects; export and import .mid files; list, add, change and delete notes; CC with shapes, pitch bend, program change, channel pressure, poly aftertouch, text, lyric and sysex events; quantize and humanize; list MIDI inputs | MIDI editor actions and lyrics tracks |
| Envelopes | 19 / 40 | volume, pan and FX parameter envelopes on tracks: list, read and write points, activate, delete; take envelopes (Volume, Pan, Mute, Pitch); take FX parameter envelopes; automation items | envelope point editing by index |
| Markers, regions, tempo | 28 / 69 | markers and regions with colors, edit and delete single markers, go to a marker or region, last marker and current region at a time, tempo map with time signature changes, grid, bar and beat conversion, take markers, stretch markers, region render matrix | marker actions such as next and previous marker |
| Project, transport, undo | 30 / 72 | open, save, project tabs, sample rate, length, project notes, title and author, undo blocks around edits, transport (play, stop, pause, record, repeat), edit cursor, time selection and loop, undo and redo | |
| Render and audio | 6 / 28 | render settings, project, stems, variants and regions (master mix or the region render matrix), loudness normalization; analysis of WAV files in Rust; items and tracks read through audio accessors and analysed without rendering | peak files, PCM sources and sinks |
| Actions | 5 / 16 | `run_action` by command ID or named command; search the action list, read and set toggle states | sections other than the main one, shortcuts |
| ExtState and config | 9 / 12 | resource path, version, ExtState and project ExtState | config variables |
| Control surfaces (`CSurf_*`) | 1 / 52 | starting a recording (`CSurf_OnRecord`) | not planned: an MCP client is not a control surface |
| UI, themes, docking, other | 21 / 140 | refresh after edits; window inspection on Windows (without the API) | mostly out of scope for an MCP server |

Extension APIs such as SWS, js_ReaScriptAPI and ReaImGui are not used. The order in which the gaps get
closed is in the [roadmap](roadmap.md).
