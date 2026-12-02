-- Marker navigation and action discovery: go to a marker or region, read the markers at a time,
-- search REAPER's action list and read or set an action's on/off state.
-- Loaded by reaper_mcp_handlers.lua with the shared helpers and the handlers table.

local S, handlers = ...

local list_markers_raw, require_int = S.list_markers_raw, S.require_int

-- The marker or region given by number (with is_region to pick between a marker and a region that
-- share a number) or by name.
local function find_marker(args)
  if args.number == nil and args.name == nil then error("give the marker's number or name", 0) end
  local number = args.number ~= nil and require_int(args.number, "number", 0) or nil
  local fallback
  for _, marker in ipairs(list_markers_raw()) do
    local wanted = (number == nil or marker.number == number) and (args.name == nil or marker.name == args.name)
    if wanted then
      if args.is_region == nil then
        if not marker.is_region then return marker end
        fallback = fallback or marker
      elseif marker.is_region == args.is_region then
        return marker
      end
    end
  end
  if fallback then return fallback end
  if args.name ~= nil then error("no marker named " .. tostring(args.name), 0) end
  error("no marker with number " .. tostring(number), 0)
end

handlers.go_to_marker = function(args)
  local marker = find_marker(args)
  -- Moves the view and, while playing, the play position too.
  reaper.SetEditCurPos(marker.position, true, true)
  return { cursor_seconds = reaper.GetCursorPosition(), marker = marker }
end

handlers.get_markers_at = function(args)
  local seconds = args.seconds or reaper.GetCursorPosition()
  if type(seconds) ~= "number" then error("seconds must be a number", 0) end
  local marker_index, region_index = reaper.GetLastMarkerAndCurRegion(0, seconds)
  local result = { seconds = seconds }
  for _, marker in ipairs(list_markers_raw()) do
    if marker.index == marker_index then result.last_marker = marker end
    if marker.index == region_index then result.region = marker end
  end
  return result
end

-- Actions --------------------------------------------------------------------------------------
local STATES = { [0] = "off", [1] = "on" }

-- A command ID from a number or a named command ("_RS..." for scripts, "_SWS..." for extensions).
local function command_id(value)
  local id = value
  if type(id) == "string" then id = reaper.NamedCommandLookup(id) end
  if type(id) ~= "number" or id <= 0 or id % 1 ~= 0 then error("unknown action: " .. tostring(value), 0) end
  return math.floor(id)
end

local function describe_action(id, name)
  local action = { command_id = id, name = name or reaper.kbd_getTextFromCmd(id, reaper.SectionFromUniqueID(0)),
    state = STATES[reaper.GetToggleCommandStateEx(0, id)] }
  local named = reaper.ReverseNamedCommandLookup(id)
  if named and named ~= "" then action.named_command = "_" .. named end
  return action
end

-- Actions of the main section whose name holds every word of the query, in any case.
handlers.search_actions = function(args)
  if type(args.query) ~= "string" or not args.query:find("%S") then error("query must name what to look for", 0) end
  local words = {}
  for word in args.query:lower():gmatch("%S+") do words[#words + 1] = word end
  local limit = args.limit and require_int(args.limit, "limit", 1) or 50
  local section = reaper.SectionFromUniqueID(0)
  local found, truncated, i = {}, false, 0
  while true do
    local id, name = reaper.kbd_enumerateActions(section, i)
    if not id or id == 0 then break end
    local lower = name:lower()
    local matches = true
    for _, word in ipairs(words) do
      if not lower:find(word, 1, true) then matches = false break end
    end
    if matches then
      if #found == limit then truncated = true break end
      found[#found + 1] = describe_action(id, name)
    end
    i = i + 1
  end
  return { actions = found, truncated = truncated }
end

handlers.get_action_state = function(args)
  return describe_action(command_id(args.command_id))
end

-- Runs a toggle action only when its state differs from the one asked for.
handlers.set_action_state = function(args)
  local id = command_id(args.command_id)
  if type(args.on) ~= "boolean" then error("on must be true or false", 0) end
  local state = reaper.GetToggleCommandStateEx(0, id)
  if state < 0 then error("action " .. id .. " has no on/off state; use run_action", 0) end
  local changed = (state == 1) ~= args.on
  if changed then reaper.Main_OnCommand(id, 0) end
  local action = describe_action(id)
  action.changed = changed
  return action
end
