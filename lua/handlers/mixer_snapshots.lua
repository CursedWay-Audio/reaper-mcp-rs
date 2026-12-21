-- Mixer snapshots: the fader, pan, mute, solo, phase, routing (main send, channel count, sends and
-- hardware outputs) and FX (enable state and parameters) of every track (and the master) saved by name in the project's ExtState, restored later and compared. Loaded by
-- reaper_mcp_handlers.lua with the shared helpers and the handlers table.

local S, handlers, dir = ...

local fx_name, gain_to_db, get_track_name, undo = S.fx_name, S.gain_to_db, S.get_track_name, S.undo

local SECTION = "reaper-mcp-mixer-snapshots"
local json = dofile(dir .. "/vendor/json.lua")
local EPSILON = 1e-9

local function check_name(name, field)
  if type(name) ~= "string" or name:match("^%s*$") or #name > 255 then
    error(field .. " must be a snapshot name of 1 to 255 bytes", 0)
  end
end

-- Track indexes from the master (-1) to the last track.
local function each_track()
  local list = { { reaper.GetMasterTrack(0), -1 } }
  for i = 0, reaper.CountTracks(0) - 1 do list[#list + 1] = { reaper.GetTrack(0, i), i } end
  return list
end

-- The settings of a send or hardware output, as REAPER names them.
local SEND_KEYS = { "D_VOL", "D_PAN", "B_MUTE", "B_PHASE", "B_MONO", "I_SENDMODE", "I_SRCCHAN", "I_DSTCHAN", "I_MIDIFLAGS" }
local SENDS, HARDWARE = 0, 1

local function guid_of(track)
  if track == reaper.GetMasterTrack(0) then return "master" end
  return reaper.GetTrackGUID(track)
end

local function capture_sends(track, category)
  local sends, seen = {}, {}
  for i = 0, reaper.GetTrackNumSends(track, category) - 1 do
    local send = { values = {} }
    for _, key in ipairs(SEND_KEYS) do send.values[key] = reaper.GetTrackSendInfo_Value(track, category, i, key) end
    if category == SENDS then
      local destination = reaper.GetTrackSendInfo_Value(track, category, i, "P_DESTTRACK")
      send.to, send.to_name = guid_of(destination), get_track_name(destination)
    else
      send.to_name = tostring((math.floor(send.values.I_DSTCHAN) & 1023) + 1)
      send.to = send.to_name
    end
    -- Two sends to the same place are told apart by their order.
    seen[send.to] = (seen[send.to] or 0) + 1
    send.id = send.to .. "#" .. seen[send.to]
    sends[#sends + 1] = send
  end
  return sends
end

local function capture_params(track, f)
  local params = {}
  for p = 0, reaper.TrackFX_GetNumParams(track, f) - 1 do
    local _, name = reaper.TrackFX_GetParamName(track, f, p, "")
    params[#params + 1] = { name = name, value = reaper.TrackFX_GetParamNormalized(track, f, p) }
  end
  return params
end

local function capture_track(track, index)
  local function value(key) return reaper.GetMediaTrackInfo_Value(track, key) end
  local fx = {}
  for f = 0, reaper.TrackFX_GetCount(track) - 1 do
    fx[#fx + 1] = { name = fx_name(track, f), enabled = reaper.TrackFX_GetEnabled(track, f),
      params = capture_params(track, f) }
  end
  return {
    guid = index == -1 and "master" or reaper.GetTrackGUID(track),
    name = get_track_name(track),
    volume = value("D_VOL"),
    pan = value("D_PAN"),
    mute = value("B_MUTE") ~= 0,
    solo = value("I_SOLO"),
    phase_inverted = value("B_PHASE") ~= 0,
    fx_enabled = value("I_FXEN") ~= 0,
    -- The master has no main send and no sends to tracks.
    main_send = index ~= -1 and value("B_MAINSEND") ~= 0 or nil,
    channels = value("I_NCHAN"),
    sends = capture_sends(track, SENDS),
    hardware_outputs = capture_sends(track, HARDWARE),
    fx = fx,
  }
end

local function capture()
  local tracks = {}
  for _, entry in ipairs(each_track()) do tracks[#tracks + 1] = capture_track(entry[1], entry[2]) end
  return tracks
end

local function load_snapshot(name, field)
  check_name(name, field)
  local length, text = reaper.GetProjExtState(0, SECTION, name)
  if length == 0 then error("no mixer snapshot named " .. name, 0) end
  return json.decode(text)
end

handlers.list_mixer_snapshots = function()
  local names, index = {}, 0
  while true do
    local found, name = reaper.EnumProjExtState(0, SECTION, index)
    if not found then break end
    names[#names + 1] = name
    index = index + 1
  end
  table.sort(names)
  return { snapshots = names }
end

handlers.delete_mixer_snapshot = function(args)
  check_name(args.name, "name")
  local length = reaper.GetProjExtState(0, SECTION, args.name)
  if length == 0 then error("no mixer snapshot named " .. args.name, 0) end
  reaper.SetProjExtState(0, SECTION, args.name, "")
  reaper.MarkProjectDirty(0)
  return { name = args.name }
end

local function by_guid(tracks)
  local map = {}
  for _, track in ipairs(tracks) do map[track.guid] = track end
  return map
end

local function near(a, b) return math.abs(a - b) <= EPSILON * math.max(1, math.abs(a), math.abs(b)) end

local function names_of(fx)
  local names = {}
  for _, entry in ipairs(fx) do names[#names + 1] = entry.name end
  return names
end

-- Pure: the differences of two lists of sends, reported as "<label>:<destination>[.setting]".
local SETTING_NAMES = { D_VOL = "volume_db", D_PAN = "pan", B_MUTE = "mute", B_PHASE = "phase_inverted",
  B_MONO = "mono", I_SENDMODE = "mode", I_SRCCHAN = "source_channel", I_DSTCHAN = "destination_channel",
  I_MIDIFLAGS = "midi_flags" }

local function diff_sends(label, from, to, change)
  local now = {}
  for _, send in ipairs(to) do now[send.id] = send end
  for _, old in ipairs(from) do
    local new = now[old.id]
    local field = label .. ":" .. old.to_name
    if not new then
      change(field, "present", "absent")
    else
      now[old.id] = nil
      for _, key in ipairs(SEND_KEYS) do
        local a, b = old.values[key], new.values[key]
        if not near(a, b) then
          if key == "D_VOL" then a, b = gain_to_db(a), gain_to_db(b) end
          change(field .. "." .. SETTING_NAMES[key], a, b)
        end
      end
    end
  end
  for _, send in ipairs(to) do
    if now[send.id] then change(label .. ":" .. send.to_name, "absent", "present") end
  end
end

-- Pure: the differences between two lists of captured tracks, matched by GUID.
local function diff(from, to)
  local changes, added, removed = {}, {}, {}
  local from_by, to_by = by_guid(from), by_guid(to)
  local function change(track, field, a, b)
    changes[#changes + 1] = { track = track.name, field = field, from = a, to = b }
  end
  for _, old in ipairs(from) do
    local new = to_by[old.guid]
    if not new then
      removed[#removed + 1] = { name = old.name, guid = old.guid }
    else
      if not near(old.volume, new.volume) then change(new, "volume_db", gain_to_db(old.volume), gain_to_db(new.volume)) end
      if not near(old.pan, new.pan) then change(new, "pan", old.pan, new.pan) end
      -- A snapshot saved before routing was part of it has no routing to compare.
      if old.sends and new.sends then
        local function routing(field, a, b) change(new, field, a, b) end
        diff_sends("send", old.sends, new.sends, routing)
        diff_sends("hardware_output", old.hardware_outputs, new.hardware_outputs, routing)
        if old.main_send ~= new.main_send then change(new, "main_send", old.main_send, new.main_send) end
        if old.channels ~= new.channels then change(new, "channels", old.channels, new.channels) end
      end
      for _, field in ipairs({ "mute", "solo", "phase_inverted", "fx_enabled" }) do
        if old[field] ~= new[field] then change(new, field, old[field], new[field]) end
      end
      local old_names, new_names = names_of(old.fx), names_of(new.fx)
      if table.concat(old_names, "\n") ~= table.concat(new_names, "\n") then
        change(new, "fx", old_names, new_names)
      else
        for i, fx in ipairs(old.fx) do
          if fx.enabled ~= new.fx[i].enabled then
            change(new, "fx_enabled:" .. fx.name, fx.enabled, new.fx[i].enabled)
          end
          for p, param in ipairs(fx.params or {}) do
            local current = (new.fx[i].params or {})[p]
            if current and not near(param.value, current.value) then
              change(new, "fx_param:" .. fx.name .. ":" .. param.name, param.value, current.value)
            end
          end
        end
      end
    end
  end
  for _, new in ipairs(to) do
    if not from_by[new.guid] then added[#added + 1] = { name = new.name, guid = new.guid } end
  end
  return { changes = changes, added_tracks = added, removed_tracks = removed }
end

handlers.save_mixer_snapshot = function(args)
  check_name(args.name, "name")
  local tracks = capture()
  local fx_count = 0
  for _, track in ipairs(tracks) do fx_count = fx_count + #track.fx end
  reaper.SetProjExtState(0, SECTION, args.name, json.encode(tracks))
  reaper.MarkProjectDirty(0)
  return { name = args.name, tracks = #tracks, fx = fx_count }
end

-- Makes the sends of one kind what the snapshot saved: changes the ones there, creates the missing
-- ones and removes the others. A send whose destination track is gone is reported.
local function restore_sends(track, category, saved, present, skipped, track_name)
  local index = {}
  for i, send in ipairs(capture_sends(track, category)) do index[send.id] = i - 1 end
  local kept = {}
  for _, send in ipairs(saved) do
    local i = index[send.id]
    if not i then
      if category == HARDWARE then
        i = reaper.CreateTrackSend(track, nil)
      elseif present[send.to] then
        i = reaper.CreateTrackSend(track, present[send.to])
      end
    end
    if i and i >= 0 then
      kept[i] = true
      for _, key in ipairs(SEND_KEYS) do
        reaper.SetTrackSendInfo_Value(track, category, i, key, send.values[key])
      end
    else
      skipped[#skipped + 1] = { track = track_name, to = send.to_name }
    end
  end
  for i = reaper.GetTrackNumSends(track, category) - 1, 0, -1 do
    if not kept[i] then reaper.RemoveTrackSend(track, category, i) end
  end
end

local function restore_params(track, f, saved)
  for p, param in ipairs(saved or {}) do
    local _, name = reaper.TrackFX_GetParamName(track, f, p - 1, "")
    if name == param.name and not near(param.value, reaper.TrackFX_GetParamNormalized(track, f, p - 1)) then
      reaper.TrackFX_SetParamNormalized(track, f, p - 1, param.value)
    end
  end
end

handlers.restore_mixer_snapshot = function(args)
  local saved = load_snapshot(args.name, "name")
  local present = {}
  for _, entry in ipairs(each_track()) do
    local track = entry[1]
    present[entry[2] == -1 and "master" or reaper.GetTrackGUID(track)] = track
  end
  return undo("restore mixer snapshot " .. args.name, function()
    local restored, missing, skipped, skipped_sends = 0, {}, {}, {}
    for _, old in ipairs(saved) do
      local track = present[old.guid]
      if not track then
        missing[#missing + 1] = { name = old.name, guid = old.guid }
      else
        restored = restored + 1
        reaper.SetMediaTrackInfo_Value(track, "D_VOL", old.volume)
        reaper.SetMediaTrackInfo_Value(track, "D_PAN", old.pan)
        reaper.SetMediaTrackInfo_Value(track, "B_MUTE", old.mute and 1 or 0)
        reaper.SetMediaTrackInfo_Value(track, "I_SOLO", old.solo)
        reaper.SetMediaTrackInfo_Value(track, "B_PHASE", old.phase_inverted and 1 or 0)
        reaper.SetMediaTrackInfo_Value(track, "I_FXEN", old.fx_enabled and 1 or 0)
        if old.sends then
          reaper.SetMediaTrackInfo_Value(track, "I_NCHAN", old.channels)
          if old.main_send ~= nil then
            reaper.SetMediaTrackInfo_Value(track, "B_MAINSEND", old.main_send and 1 or 0)
          end
          restore_sends(track, SENDS, old.sends, present, skipped_sends, old.name)
          restore_sends(track, HARDWARE, old.hardware_outputs, present, skipped_sends, old.name)
        end
        for f, fx in ipairs(old.fx) do
          -- An FX is the same one only when the plugin at that place has the saved name.
          if f <= reaper.TrackFX_GetCount(track) and fx_name(track, f - 1) == fx.name then
            restore_params(track, f - 1, fx.params)
            reaper.TrackFX_SetEnabled(track, f - 1, fx.enabled)
          else
            skipped[#skipped + 1] = { track = old.name, fx = fx.name, position = f - 1 }
          end
        end
      end
    end
    return { name = args.name, restored_tracks = restored, missing_tracks = missing, skipped_fx = skipped,
      skipped_sends = skipped_sends }
  end)
end

-- Compares snapshot a with snapshot b, or with the mixer as it is now when b is omitted.
handlers.diff_mixer_snapshots = function(args)
  local from = load_snapshot(args.a, "a")
  local to = args.b ~= nil and load_snapshot(args.b, "b") or capture()
  local result = diff(from, to)
  result.a = args.a
  result.b = args.b
  return result
end
