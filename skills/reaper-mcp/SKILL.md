---
name: reaper-mcp
description: Work on a real REAPER project through the reaper-mcp-rs tools: export stems and MIDI, render and check the master, build a project from stems, add and set up FX, recover when REAPER is busy or shows a dialog. Use when the reaper MCP tools are available.
---

# reaper-mcp recipes

Always call `health()` first; `tools` in its reply names the active profile (`REAPER_MCP_PROFILE`) and the tools the user switched off (`REAPER_MCP_DISABLED_TOOLS`): a tool that is not listed is hidden on purpose, so ask the user instead of looking for a way around it. Never close, quit or kill REAPER. Track arguments are zero-based; -1 is master.

## Recover when REAPER is busy or a dialog is open
1. `health()`: busy means a long command is running; wait and call `health()` again.
2. connected=false with a stale heartbeat: a modal dialog is probably open. `inspect_reaper_windows()` lists the windows; ask the user to answer the dialog. `close_reaper_fx_windows()` closes plugin windows only.
3. Never restart REAPER; `reload_bridge()` reloads only the bridge, and only when the user agrees.

## Work in your own project tab
1. `new_project_tab()`.
2. At once, before any change: `save_project()` with `path` in a scratch folder under a new name (such as `<temp folder>/agent-scratch/<unique name>.rpp`) and `switch: true`. A tab left without a name can bring up auto-save error windows.
3. At the end `save_project()` your own tab, find its index with `list_projects()` and close only it with `close_project_tab()`. Never save or close the user's tabs.

## Export stems and MIDI per track
1. `list_tracks()` and `list_items()` show which tracks hold MIDI and which audio.
2. MIDI items: `export_midi_item()` to a .mid file.
3. Audio tracks only: `render_stems()` to a new folder; do not render MIDI tracks to WAV.
4. Read `warnings` in the result; if a source was offline, repeat with `fresh`.

## Render the master and check it
1. `get_render_settings()`, then `render_project()` to a new file name (never overwrite).
2. `analyze_audio()` on the file for peak, loudness and clipping; `compare_audio()` against a reference.
3. Compare integrated loudness and true peak with the targets in the resource `reaper-mcp://loudness-targets` (the same data as `loudness-targets.json` next to this skill): the platform the user names, or the genre range as a starting point. A master louder than a platform's level is turned down there, so do not push past it; keep true peak at or below the listed maximum.

## Build a project from stems
1. `new_project_tab()` (or `get_project_info()` for the open one), `create_track()` per stem.
2. `insert_media()` puts a file on a track; MIDI goes in with `import_midi()` (add import_tempo_map to take the file's tempo map).
3. `set_tempo_map()` before MIDI when the file has none; `save_project()` with a path.

## Add and set up FX
1. `list_plugins()` with scope "installed" and a filter gives the exact name for `add_fx()`.
2. `list_fx_params()` then `set_fx_param()` (or `set_fx_params()` for several).
3. `save_project()` so the state survives a reload.

## Check that an edit worked
`measure_change()` measures a track (or an item), runs the edits, measures again and returns before, after and the delta. Give `require` (a `metric` such as integrated_lufs or peak_dbfs, with `min` and/or `max`) and a change that misses it is undone. Put edits only in `calls`. It sees items and take FX, not track FX or the fader: render and `analyze_audio` for those.

`tune_param()` finds the value of a take FX parameter that brings a measured number of the track to a target; it changes nothing when the target is out of reach.

## A/B a mix
`save_mixer_snapshot()` before a mix task and again after it (two names), `diff_mixer_snapshots()` shows what moved, `restore_mixer_snapshot()` goes back to either. It covers fader, pan, mute, solo, phase, main send, sends, hardware outputs, FX enable and FX parameters, not envelopes or take FX.

## Large projects
Use `batch()` for many small calls and `list_midi_notes()` with limit and offset for long MIDI items.
