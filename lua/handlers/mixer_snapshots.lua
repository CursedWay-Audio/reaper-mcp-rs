-- Mixer snapshots: the fader, pan, mute, solo, phase and FX enable state of every track (and the
-- master) saved by name in the project's ExtState, restored later and compared. Loaded by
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

local function capture_track(track, index)
  local function value(key) return reaper.GetMediaTrackInfo_Value(track, key) end
  local fx = {}
  for f = 0, reaper.TrackFX_GetCount(track) - 1 do
    fx[#fx + 1] = { name = fx_name(track, f), enabled = reaper.TrackFX_GetEnabled(track, f) }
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

handlers.restore_mixer_snapshot = function(args)
  local saved = load_snapshot(args.name, "name")
  local present = {}
  for _, entry in ipairs(each_track()) do
    local track = entry[1]
    present[entry[2] == -1 and "master" or reaper.GetTrackGUID(track)] = track
  end
  return undo("restore mixer snapshot " .. args.name, function()
    local restored, missing, skipped = 0, {}, {}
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
        for f, fx in ipairs(old.fx) do
          -- An FX is the same one only when the plugin at that place has the saved name.
          if f <= reaper.TrackFX_GetCount(track) and fx_name(track, f - 1) == fx.name then
            reaper.TrackFX_SetEnabled(track, f - 1, fx.enabled)
          else
            skipped[#skipped + 1] = { track = old.name, fx = fx.name, position = f - 1 }
          end
        end
      end
    end
    return { name = args.name, restored_tracks = restored, missing_tracks = missing, skipped_fx = skipped }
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
