# reaper-mcp-rs: how to work with REAPER through these tools

Start
- Call `health()` first. connected=false: REAPER is not running or the bridge is not loaded; tell the user.
- busy {command, seconds}: REAPER is working (a long render). Wait; it is not frozen unless over_limit is true. Never close, quit or force-kill REAPER and never close projects: the user may have several open with unsaved work.
- A stale heartbeat usually means a modal dialog is open or REAPER is not running. Ask the user to look at REAPER; do not click around.

Arguments
- Track arguments are zero-based indexes; -1 is the master track. The argument is `track` in most tools, `index` in a few (`rename_track`, `set_track_folder_depth`). Read the tool schema, do not guess names.
- Find plugin names with `list_plugins()` and scope "installed" before `add_fx()`; do not guess names.
- Large results: read page by page (`limit`, `offset`, `next_offset`), `compact` where offered. Use `batch()` for many small calls.

Files and projects
- The user or another agent can switch the project tab between two calls. Call `expect_project(project)` with your project's path or file name (or pass `expected_project` on a call): changes are then refused while another project is active.
- Work on copies; never overwrite a user's file without asking. `save_project()` before `open_project()`; pass discard_unsaved only when the user says so.
- Own project tab for tests: `new_project_tab()`, then at once `save_project()` with `path` in a scratch folder under a new name (such as <temp folder>/agent-scratch/<unique name>.rpp) and `switch: true`, before any change (an unnamed tab can bring up auto-save error windows). At the end close only your own tab; never save or close the user's tabs.
- MIDI tracks leave as .mid (`export_midi_item()`); render only audio tracks as WAV unless the user asks otherwise.
- Read the `warnings` of every render (`render_project()`, `render_stems()`); use `fresh` when a source just changed. Offline media is brought online by itself; a warning means a file is missing or unreadable.
- Recipes for common jobs are in the skill reaper-mcp (skills/reaper-mcp/SKILL.md in the repository).
