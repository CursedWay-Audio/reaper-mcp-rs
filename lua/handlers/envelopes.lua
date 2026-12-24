-- Automation envelope handlers.
-- Loaded by reaper_mcp_handlers.lua with the shared helpers and the handlers table.

local S, handlers = ...

local db_to_gain, find_param, fx_name, gain_to_db, get_track_name, resolve_fx, resolve_track, undo = S.db_to_gain, S.find_param, S.fx_name, S.gain_to_db, S.get_track_name, S.resolve_fx, S.resolve_track, S.undo
local fx_envelope, resolve_chain = S.fx_envelope, S.resolve_chain

-- Automation envelopes of a track and everything that sets the level after its FX chain.
-- The track volume envelope and the fader act after the plugins, so they move the
-- ceiling of a limiter on the same track; this makes that visible.
local TRACK_ENVELOPES = {
  "Volume", "Volume (Pre-FX)", "Trim Volume", "Pan", "Pan (Pre-FX)", "Width", "Width (Pre-FX)", "Mute",
}

local function envelope_flags(env)
  local ok, chunk = reaper.GetEnvelopeStateChunk(env, "", false)
  if not ok then return nil, nil, chunk end
  local active = chunk:match("\nACT%s+(%d)")
  local visible = chunk:match("\nVIS%s+(%d)")
  return active, visible, chunk
end

local function describe_envelope(env, name)
  local count = reaper.CountEnvelopePoints(env)
  local mode = reaper.GetEnvelopeScalingMode(env)
  local is_volume = name:find("Volume", 1, true) ~= nil
  local low, high, first_time, last_time
  for i = 0, count - 1 do
    local _, time, value = reaper.GetEnvelopePoint(env, i)
    local shown = value
    if is_volume then shown = gain_to_db(reaper.ScaleFromEnvelopeMode(mode, value)) end
    if low == nil or shown < low then low = shown end
    if high == nil or shown > high then high = shown end
    if first_time == nil then first_time = time end
    last_time = time
  end
  local active, visible = envelope_flags(env)
  return {
    name = name,
    active = active == "1",
    visible = visible == "1",
    points = count,
    unit = is_volume and "dB" or (name:find("Mute", 1, true) and "0/1" or "-1..1"),
    min = low,
    max = high,
    first_point_seconds = first_time,
    last_point_seconds = last_time,
  }
end

handlers.list_track_envelopes = function(args)
  local track, index = resolve_track(args.track)
  local envelopes = {}
  for _, name in ipairs(TRACK_ENVELOPES) do
    local env = reaper.GetTrackEnvelopeByName(track, name)
    if env then envelopes[#envelopes + 1] = describe_envelope(env, name) end
  end
  local fx_envelopes = {}
  local checked = args.include_all_parameters and 1e9 or 4096
  for fx = 0, reaper.TrackFX_GetCount(track) - 1 do
    for param = 0, math.min(reaper.TrackFX_GetNumParams(track, fx), checked) - 1 do
      local env = reaper.GetFXEnvelope(track, fx, param, false)
      if env then
        local _, param_name = reaper.TrackFX_GetParamName(track, fx, param, "")
        local entry = describe_envelope(env, param_name)
        entry.fx = fx
        entry.fx_name = fx_name(track, fx)
        entry.param = param
        fx_envelopes[#fx_envelopes + 1] = entry
      end
    end
  end
  return { track = index, name = get_track_name(track), envelopes = envelopes, fx_envelopes = fx_envelopes }
end

-- Switches an automation envelope on or off without deleting its points. This is a debugging
-- aid: a volume envelope that is active changes the level after the FX chain.
handlers.set_envelope_active = function(args)
  local track = resolve_track(args.track)
  if type(args.envelope) ~= "string" or type(args.active) ~= "boolean" then
    error("envelope (name) and active (boolean) are required")
  end
  local env
  if args.fx ~= nil then
    local fx = resolve_fx(track, args.fx)
    env = reaper.GetFXEnvelope(track, fx, find_param(track, fx, args.envelope), false)
  else
    env = reaper.GetTrackEnvelopeByName(track, args.envelope)
  end
  if not env then error("no such envelope on this track: " .. args.envelope) end
  return undo("set envelope active", function()
    local ok, chunk = reaper.GetEnvelopeStateChunk(env, "", false)
    if not ok then error("could not read the envelope state") end
    local wanted = args.active and "1" or "0"
    local updated, replaced = chunk:gsub("(\nACT%s+)%d", "%1" .. wanted, 1)
    if replaced == 0 then error("the envelope state has no ACT line") end
    if not reaper.SetEnvelopeStateChunk(env, updated, false) then error("REAPER refused the envelope state") end
    local active = envelope_flags(env)
    return { envelope = args.envelope, active = active == "1" }
  end)
end

-- Envelope points -----------------------------------------------------------------------------
-- The actions that toggle the track volume and pan envelopes.
local NEW_ENVELOPE_COMMANDS = { Volume = 40406, Pan = 40407 }

-- Shows the envelope, which creates it. REAPER moves the fader (or pan) into the new envelope and
-- resets the control, so both are put back: the mix must not change behind the caller's back.
local function create_track_envelope(track, name, command)
  local volume = reaper.GetMediaTrackInfo_Value(track, "D_VOL")
  local pan = reaper.GetMediaTrackInfo_Value(track, "D_PAN")
  for i = 0, reaper.CountTracks(0) - 1 do reaper.SetTrackSelected(reaper.GetTrack(0, i), false) end
  reaper.SetTrackSelected(track, true)
  reaper.Main_OnCommand(command, 0)
  local env = reaper.GetTrackEnvelopeByName(track, name)
  if not env then error("could not create the " .. name .. " envelope") end
  reaper.SetMediaTrackInfo_Value(track, "D_VOL", volume)
  reaper.SetMediaTrackInfo_Value(track, "D_PAN", pan)
  return env, gain_to_db(volume), gain_to_db(reaper.GetMediaTrackInfo_Value(track, "D_VOL"))
end

-- Point values ---------------------------------------------------------------------------------
-- value_db -150 is what a gain of zero reads as, so it writes zero back.
local SILENCE_DB = -150
-- The bridge writes numbers with 14 digits, so a time that was read may be a little off the stored one.
local TIME_EPS = 1e-9

-- Checks the points and the replaced range (start, end; both ends included) before anything changes.
local function check_points(args)
  if type(args.points) ~= "table" then error("points must be a list of {time, value} or {time, value_db}", 0) end
  local from, to = args.start, args["end"]
  for key, bound in pairs({ start = from, ["end"] = to }) do
    if type(bound) ~= "number" then error(key .. " must be a number of seconds", 0) end
  end
  if (from or to) and args.clear == false then error("start and end replace points, so clear cannot be false", 0) end
  if from and to and from > to then error("start must not be after end", 0) end
  for i, point in ipairs(args.points) do
    if type(point.time) ~= "number" or type(point.value_db or point.value) ~= "number" then
      error("point " .. i .. ": each point needs time and value (or value_db)", 0)
    end
    if (from and point.time < from - TIME_EPS) or (to and point.time > to + TIME_EPS) then
      error("point " .. i .. " is outside start..end", 0)
    end
  end
end

local function write_points(env, args)
  if args.clear ~= false then
    -- DeleteEnvelopePointRange leaves a point at its end time, so step just past it.
    reaper.DeleteEnvelopePointRange(env, args.start and args.start - TIME_EPS or -1e9,
      args["end"] and args["end"] + TIME_EPS or 1e9)
  end
  local mode = reaper.GetEnvelopeScalingMode(env)
  for _, point in ipairs(args.points) do
    local value = point.value
    if point.value_db ~= nil then
      local gain = point.value_db <= SILENCE_DB and 0 or db_to_gain(point.value_db)
      value = reaper.ScaleToEnvelopeMode(mode, gain)
    end
    reaper.InsertEnvelopePoint(env, point.time, value, point.shape or 0, point.tension or 0, false, true)
  end
  reaper.Envelope_SortPoints(env)
  return reaper.CountEnvelopePoints(env)
end

-- The take envelope, or with create = true a new one made by its toggle action.
local TAKE_ENVELOPE_COMMANDS = { Volume = 40693, Pan = 40694, Mute = 40695, Pitch = 41612 }

local function item_take(args)
  local track = resolve_track(args.track)
  local item = reaper.GetTrackMediaItem(track, S.require_int(args.item, "item", 0))
  if not item then error("item index is out of range", 0) end
  local take = reaper.GetActiveTake(item)
  if not take then error("the item has no active take", 0) end
  return take, item
end

local function take_envelope_command(name)
  local command = TAKE_ENVELOPE_COMMANDS[name]
  if not command then error("envelope must be Volume, Pan, Mute or Pitch", 0) end
  return command
end

local function write_take_points(args)
  local take, item = item_take(args)
  local command = take_envelope_command(args.envelope)
  check_points(args)
  return undo("set take envelope points", function()
    local env = reaper.GetTakeEnvelopeByName(take, args.envelope)
    if not env then
      -- The take envelope actions work on the selected items.
      reaper.SelectAllMediaItems(0, false)
      reaper.SetMediaItemSelected(item, true)
      reaper.Main_OnCommand(command, 0)
      env = reaper.GetTakeEnvelopeByName(take, args.envelope)
      if not env then error("could not create the take " .. args.envelope .. " envelope", 0) end
    end
    local count = write_points(env, args)
    reaper.UpdateItemInProject(item)
    return { envelope = args.envelope, points = count }
  end)
end

-- Replaces (or, with clear = false, adds to) the points of a track envelope ("Volume", "Pan", ...),
-- of an FX parameter envelope (give fx and the parameter as `envelope`) or, with item, of the
-- active take. For Volume give value_db; for the others give value (the envelope's own range).
handlers.set_envelope_points = function(args)
  if args.item ~= nil and args.fx == nil then return write_take_points(args) end
  check_points(args)
  local track = resolve_track(args.track)
  local env, command, chain, fx, param
  if args.fx ~= nil then
    chain = resolve_chain(args)
    fx = resolve_fx(chain, args.fx)
    param = find_param(chain, fx, args.envelope)
  else
    if type(args.envelope) ~= "string" then error("envelope must be a name such as Volume or Pan") end
    env = reaper.GetTrackEnvelopeByName(track, args.envelope)
    if not env then
      command = NEW_ENVELOPE_COMMANDS[args.envelope]
      if not command then error("no such envelope on this track: " .. args.envelope) end
    end
  end
  return undo("set envelope points", function()
    local fader_before, fader_after
    if command then env, fader_before, fader_after = create_track_envelope(track, args.envelope, command) end
    if chain then env = fx_envelope(chain, fx, param, true) end
    if not env then error("could not create the FX envelope") end
    return { points = write_points(env, args), fader_db_before = fader_before, fader_db_after = fader_after }
  end)
end

-- Reading points ------------------------------------------------------------------------------
local DEFAULT_LIMIT = 1000

local function envelope_to_read(args)
  local env
  if args.fx ~= nil then
    local chain = resolve_chain(args)
    local fx = resolve_fx(chain, args.fx)
    env = fx_envelope(chain, fx, find_param(chain, fx, args.envelope), false)
  elseif args.item ~= nil then
    local take = item_take(args)
    take_envelope_command(args.envelope)
    env = reaper.GetTakeEnvelopeByName(take, args.envelope)
  else
    if type(args.envelope) ~= "string" then error("envelope must be a name such as Volume or Pan", 0) end
    env = reaper.GetTrackEnvelopeByName(resolve_track(args.track), args.envelope)
  end
  if not env then error("no such envelope: " .. tostring(args.envelope), 0) end
  return env
end

local function unit_of(args)
  if args.fx ~= nil then return "parameter" end
  if args.envelope:find("Volume", 1, true) then return "dB" end
  if args.envelope == "Mute" then return "0/1" end
  if args.envelope == "Pitch" then return "semitones" end
  return "-1..1"
end

-- The points of the envelope itself (not of its automation items) in the shape that
-- set_envelope_points takes. A result that is not the whole envelope carries start and end, so that
-- writing it back replaces only what was read.
handlers.get_envelope_points = function(args)
  local env = envelope_to_read(args)
  local from, to = args.start, args["end"]
  local limit = args.limit and S.require_int(args.limit, "limit", 1) or DEFAULT_LIMIT
  local offset = args.offset and S.require_int(args.offset, "offset", 0) or 0
  local unit = unit_of(args)
  local mode = reaper.GetEnvelopeScalingMode(env)
  local found = {}
  for i = 0, reaper.CountEnvelopePoints(env) - 1 do
    local _, time, value, shape, tension = reaper.GetEnvelopePoint(env, i)
    if (not from or time >= from - TIME_EPS) and (not to or time <= to + TIME_EPS) then
      local point = { time = time, shape = math.floor(shape), tension = tension }
      if unit == "dB" then
        point.value_db = gain_to_db(reaper.ScaleFromEnvelopeMode(mode, value))
      else
        point.value = value
      end
      found[#found + 1] = point
    end
  end
  if offset > 0 and offset >= #found then error("offset is past the last point (" .. #found .. " points)", 0) end
  local last = math.min(offset + limit, #found)
  -- Points that share a time stay on one page: writing a page back replaces its whole time span.
  local function share_time(a, b) return math.abs(found[a].time - found[b].time) <= TIME_EPS end
  while offset > 0 and share_time(offset, offset + 1) do offset = offset - 1 end
  while last > 0 and last < #found and share_time(last, last + 1) do last = last + 1 end
  local points = {}
  for i = offset + 1, last do points[#points + 1] = found[i] end
  if offset > 0 or last < #found then
    from, to = points[1].time, points[#points].time
  end
  return {
    track = args.track, item = args.item, fx = args.fx, envelope = args.envelope, unit = unit,
    total = #found, offset = offset, next_offset = last < #found and last or nil,
    start = from, ["end"] = to, points = points,
  }
end

-- Take envelopes ------------------------------------------------------------------------------
-- The active take's Volume, Pan, Mute and Pitch envelopes. Point times are seconds from the start
-- of the item.
handlers.list_take_envelopes = function(args)
  local take = item_take(args)
  local envelopes = {}
  for i = 0, reaper.CountTakeEnvelopes(take) - 1 do
    local env = reaper.GetTakeEnvelope(take, i)
    local _, name = reaper.GetEnvelopeName(env, "")
    envelopes[#envelopes + 1] = describe_envelope(env, name)
  end
  return envelopes
end

handlers.set_take_envelope_points = function(args) return write_take_points(args) end

-- Automation items ----------------------------------------------------------------------------
-- On a track envelope ("Volume", "Pan" ...) or an FX parameter envelope (fx and the parameter as
-- `envelope`); the envelope must exist.
local function existing_envelope(args)
  local track = resolve_track(args.track)
  if type(args.envelope) ~= "string" and type(args.envelope) ~= "number" then
    error("envelope must be a name such as Volume, or with fx a parameter", 0)
  end
  local env
  if args.fx ~= nil then
    local fx = resolve_fx(track, args.fx)
    env = reaper.GetFXEnvelope(track, fx, find_param(track, fx, args.envelope), false)
  else
    env = reaper.GetTrackEnvelopeByName(track, args.envelope)
  end
  if not env then error("no such envelope on this track: " .. tostring(args.envelope), 0) end
  return env, track
end

local AUTOMATION_FIELDS = { position = "D_POSITION", length = "D_LENGTH", start_offset = "D_STARTOFFS",
  play_rate = "D_PLAYRATE", baseline = "D_BASELINE", amplitude = "D_AMPLITUDE" }

local function list_automation(env)
  local items = {}
  for i = 0, reaper.CountAutomationItems(env) - 1 do
    local entry = { index = i, pool_id = math.floor(reaper.GetSetAutomationItemInfo(env, i, "D_POOL_ID", 0, false)) }
    for key, field in pairs(AUTOMATION_FIELDS) do entry[key] = reaper.GetSetAutomationItemInfo(env, i, field, 0, false) end
    entry["loop"] = reaper.GetSetAutomationItemInfo(env, i, "D_LOOPSRC", 0, false) ~= 0
    items[#items + 1] = entry
  end
  return items
end

local function automation_index(env, index)
  local i = S.require_int(index, "index", 0)
  if i >= reaper.CountAutomationItems(env) then error("automation item index is out of range", 0) end
  return i
end

handlers.list_automation_items = function(args)
  return list_automation(existing_envelope(args))
end

handlers.insert_automation_item = function(args)
  local env = existing_envelope(args)
  if type(args.position) ~= "number" or args.position < 0 then error("position must be a number of seconds >= 0", 0) end
  if type(args.length) ~= "number" or args.length <= 0 then error("length must be a number of seconds > 0", 0) end
  return undo("insert automation item", function()
    reaper.InsertAutomationItem(env, args.pool_id or -1, args.position, args.length)
    return list_automation(env)
  end)
end

handlers.set_automation_item = function(args)
  local env = existing_envelope(args)
  local index = automation_index(env, args.index)
  return undo("set automation item", function()
    for key, field in pairs(AUTOMATION_FIELDS) do
      if args[key] ~= nil then
        if type(args[key]) ~= "number" then error(key .. " must be a number", 0) end
        reaper.GetSetAutomationItemInfo(env, index, field, args[key], true)
      end
    end
    if args["loop"] ~= nil then reaper.GetSetAutomationItemInfo(env, index, "D_LOOPSRC", args["loop"] and 1 or 0, true) end
    return list_automation(env)
  end)
end

-- REAPER has no function that deletes an automation item; remove its POOLEDENVINST line from
-- the envelope state, matched by pool and position.
handlers.delete_automation_item = function(args)
  local env = existing_envelope(args)
  local index = automation_index(env, args.index)
  local pool = math.floor(reaper.GetSetAutomationItemInfo(env, index, "D_POOL_ID", 0, false))
  local position = reaper.GetSetAutomationItemInfo(env, index, "D_POSITION", 0, false)
  return undo("delete automation item", function()
    local ok, chunk = reaper.GetEnvelopeStateChunk(env, "", false)
    if not ok then error("could not read the envelope state", 0) end
    local lines, removed = {}, false
    for line in (chunk .. "\n"):gmatch("(.-)\n") do
      local id, pos = line:match("^%s*POOLEDENVINST%s+(%-?%d+)%s+([%d%.%-e]+)")
      if not removed and id and tonumber(id) == pool and math.abs(tonumber(pos) - position) < 1e-6 then
        removed = true
      else
        lines[#lines + 1] = line
      end
    end
    if not removed then error("the automation item was not found in the envelope state", 0) end
    if not reaper.SetEnvelopeStateChunk(env, table.concat(lines, "\n"), false) then
      error("REAPER refused the envelope state", 0)
    end
    return list_automation(env)
  end)
end

-- Deleting an envelope ------------------------------------------------------------------------
-- Removes the envelope's block (found by its EGUID) from the track state.
local function without_block(chunk, guid)
  local lines = {}
  for line in (chunk .. "\n"):gmatch("(.-)\n") do lines[#lines + 1] = line end
  local at
  for i, line in ipairs(lines) do
    if line:match("^%s*EGUID%s+") and line:find(guid, 1, true) then at = i break end
  end
  if not at then return nil end
  local start = at
  while start > 1 and not lines[start]:match("^%s*<") do start = start - 1 end
  local depth, stop = 0, nil
  for i = start, #lines do
    if lines[i]:match("^%s*<") then depth = depth + 1 end
    if lines[i]:match("^%s*>%s*$") then
      depth = depth - 1
      if depth == 0 then stop = i break end
    end
  end
  if not stop then return nil end
  local kept = {}
  for i, line in ipairs(lines) do
    if i < start or i > stop then kept[#kept + 1] = line end
  end
  return table.concat(kept, "\n")
end

handlers.delete_envelope = function(args)
  local env, track = existing_envelope(args)
  local ok, env_chunk = reaper.GetEnvelopeStateChunk(env, "", false)
  local guid = ok and env_chunk:match("\n%s*EGUID%s+(%S+)")
  if not guid then error("the envelope state has no EGUID", 0) end
  return undo("delete envelope", function()
    local _, chunk = reaper.GetTrackStateChunk(track, "", false)
    local updated = without_block(chunk, guid)
    if not updated then error("the envelope was not found in the track state", 0) end
    if not reaper.SetTrackStateChunk(track, updated, false) then error("REAPER refused the track state", 0) end
    return { deleted = args.envelope }
  end)
end
