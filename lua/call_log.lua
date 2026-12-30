-- The call log and the pause switch, shared by the bridge and reaper_mcp_log_window.lua. Both live
-- in the IPC directory: `calls.log` (one line per call, tab-separated: time, status, milliseconds,
-- command; never arguments, results or error messages) and `paused` (exists while the user has
-- paused changes).

local M = { LIMIT = 200 }

-- Commands that change nothing, allowed while paused: the tools of `READ_ONLY_TOOLS` in
-- src/policy.rs and the commands the server sends for them (tests/bridge_call_log.rs compares).
local READS = [[
analyze_audio analyze_item analyze_track check_stems compare_audio describe_track diff_mixer_snapshots
discover_drum_map find_silence format_fx_param get_action_state get_eq_bands get_ext_state
get_envelope_points get_fx_pins get_grid get_markers_at get_param_modulation get_project_info get_project_notes
get_region_render_matrix get_render_settings get_selection get_tempo_map get_track
get_track_groups get_track_meters get_transport health inspect_reaper_windows
list_automation_items list_fx list_fx_param_choices list_fx_params list_fx_presets list_fx_tree
list_hardware_outputs list_inputs list_items list_markers list_midi_events list_midi_notes
list_outputs list_plugins list_projects list_sends list_stretch_markers list_take_envelopes
list_take_markers list_takes list_track_envelopes list_track_lanes list_tracks project_snapshot
read_project_file search_actions
get_track_state_chunk list_mixer_snapshots read_audio reload
]]

local reads = {}
for name in READS:gmatch("%S+") do reads[name] = true end

-- Whether the command may change something. A batch does when any of its calls may.
function M.is_change(command, args)
  if command == "guarded" and type(args) == "table" then command, args = args.command, args.args end
  if command ~= "batch" then return not reads[command] end
  if type(args) ~= "table" or type(args.calls) ~= "table" then return true end
  for _, call in ipairs(args.calls) do
    if type(call) ~= "table" or not reads[call.tool] then return true end
  end
  return false
end

local function path(dir, name) return dir .. package.config:sub(1, 1) .. name end

function M.paused(dir)
  local file = io.open(path(dir, "paused"), "rb")
  if file then file:close() end
  return file ~= nil
end

function M.set_paused(dir, paused)
  if not paused then
    os.remove(path(dir, "paused"))
    return
  end
  local file = io.open(path(dir, "paused"), "wb")
  if file then file:close() end
end

-- The logged lines, oldest first.
function M.read(dir)
  local lines = {}
  local file = io.open(path(dir, "calls.log"), "rb")
  if not file then return lines end
  for line in (file:read("a") or ""):gmatch("[^\n]+") do lines[#lines + 1] = line end
  file:close()
  return lines
end

-- Adds a call to `lines` (from `read`), drops the oldest ones over the limit and saves them.
function M.append(dir, lines, status, milliseconds, command)
  lines[#lines + 1] = string.format("%d\t%s\t%d\t%s", os.time(), status, math.floor(milliseconds + 0.5), command)
  while #lines > M.LIMIT do table.remove(lines, 1) end
  local target = path(dir, "calls.log")
  local file = io.open(target .. ".tmp", "wb")
  if not file then return end
  file:write(table.concat(lines, "\n"), "\n")
  file:close()
  os.remove(target)
  os.rename(target .. ".tmp", target)
end

return M
