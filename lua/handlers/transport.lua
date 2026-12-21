-- Transport, edit cursor, time selection, loop range, undo and redo.
-- Loaded by reaper_mcp_handlers.lua with the shared helpers and the handlers table.

local S, handlers = ...

local bbt, get_track_name, gain_to_db, require_int, resolve_track = S.bbt, S.get_track_name, S.gain_to_db, S.require_int, S.resolve_track

-- GetPlayState bits: 1 playing, 2 paused, 4 recording.
local function play_state()
  local bits = reaper.GetPlayState()
  if bits & 4 ~= 0 then return "recording" end
  if bits & 2 ~= 0 then return "paused" end
  if bits & 1 ~= 0 then return "playing" end
  return "stopped"
end

local METER_CHANNELS = 8 -- a track with more channels reports its first eight

-- One track's meters: per channel the current peak and the held peak in dB, and the loudest of each.
local function track_meters(track, index, clear_hold)
  local channels, peak, hold = {}, -150, -150
  local count = math.min(math.max(math.floor(reaper.GetMediaTrackInfo_Value(track, "I_NCHAN")), 1), METER_CHANNELS)
  for channel = 0, count - 1 do
    local peak_db = gain_to_db(reaper.Track_GetPeakInfo(track, channel))
    -- Track_GetPeakHoldDB returns dB * 0.01.
    local hold_db = reaper.Track_GetPeakHoldDB(track, channel, clear_hold) * 100
    channels[#channels + 1] = { channel = channel, peak_db = peak_db, hold_db = hold_db }
    peak, hold = math.max(peak, peak_db), math.max(hold, hold_db)
  end
  return { track = index, name = get_track_name(track), peak_db = peak, hold_db = hold, channels = channels }
end

-- Peak and peak hold of the tracks (default all, -1 is the master) as REAPER's meters show them.
-- They move only while the project plays or records.
handlers.get_track_meters = function(args)
  local list = args.tracks
  if list == nil then
    list = {}
    for index = 0, reaper.CountTracks(0) - 1 do list[#list + 1] = index end
  end
  local tracks = {}
  for _, ref in ipairs(list) do
    local track, index = resolve_track(ref, "tracks")
    tracks[#tracks + 1] = track_meters(track, index, args.reset_hold == true)
  end
  local state = play_state()
  local playing = state == "playing" or state == "recording"
  local result = { playing = playing, tracks = tracks }
  if not playing then result.note = "meters move only during playback; the transport is " .. state end
  return result
end

local function range(is_loop)
  local start, stop = reaper.GetSet_LoopTimeRange(false, is_loop, 0, 0, false)
  if stop <= start then return nil end
  return { start = start, ["end"] = stop, start_bbt = bbt(start), end_bbt = bbt(stop) }
end

local function transport_state()
  local cursor = reaper.GetCursorPosition()
  local state = play_state()
  return {
    state = state,
    play_position = state == "stopped" and cursor or reaper.GetPlayPosition(),
    edit_cursor = cursor,
    edit_cursor_bbt = bbt(cursor),
    time_selection = range(false),
    loop = range(true),
    ["repeat"] = reaper.GetSetRepeat(-1) == 1,
  }
end

-- A time from seconds, or from a bar and beat (both 1-based) through the tempo map.
local function time_of(seconds, bar, beat, field)
  if bar ~= nil then
    return reaper.TimeMap2_beatsToTime(0, (beat or 1) - 1, require_int(bar, field, 1) - 1)
  end
  return seconds
end

handlers.get_transport = function()
  return transport_state()
end

local TRANSPORT_ACTIONS = {
  play = function() reaper.OnPlayButton() end,
  stop = function() reaper.OnStopButton() end,
  pause = function() reaper.OnPauseButton() end,
  record = function() reaper.CSurf_OnRecord() end,
}

handlers.transport = function(args)
  if args.action == nil and args["repeat"] == nil then error("give an action or repeat", 0) end
  local action = args.action and TRANSPORT_ACTIONS[args.action]
  if args.action ~= nil and not action then error("action must be play, stop, pause or record", 0) end
  if args["repeat"] ~= nil then reaper.GetSetRepeat(args["repeat"] and 1 or 0) end
  if action then action() end
  return transport_state()
end

handlers.set_edit_cursor = function(args)
  local time = time_of(args.seconds, args.bar, args.beat, "bar")
  if type(time) ~= "number" then error("give bar (and beat) or seconds", 0) end
  if time < 0 then error("the position is before the project start", 0) end
  reaper.SetEditCurPos(time, args.move_view == true, args.seek_play == true)
  return transport_state()
end

-- Sets the time selection, or the loop range with loop = true; clear removes it. With REAPER's
-- default "loop points linked to time selection" the other range follows; the result shows both.
handlers.set_time_selection = function(args)
  local is_loop = args.loop == true
  if args.clear == true then
    reaper.GetSet_LoopTimeRange(true, is_loop, 0, 0, false)
    return transport_state()
  end
  local start = time_of(args.start_seconds, args.start_bar, args.start_beat, "start_bar")
  local stop = time_of(args.end_seconds, args.end_bar, args.end_beat, "end_bar")
  if type(start) ~= "number" or type(stop) ~= "number" then
    error("give start and end in seconds or bars, or clear", 0)
  end
  if start < 0 then error("the start is before the project start", 0) end
  if stop <= start then error("the end must be after the start", 0) end
  reaper.GetSet_LoopTimeRange(true, is_loop, start, stop, false)
  return transport_state()
end

local function history()
  return { next_undo = reaper.Undo_CanUndo2(0), next_redo = reaper.Undo_CanRedo2(0) }
end

-- Undoes or redoes up to `steps` steps and names each one, as REAPER's Edit menu does.
local function step(args, can, act, key)
  local steps = require_int(args.steps or 1, "steps", 1)
  local done = {}
  for _ = 1, steps do
    local name = can(0)
    if not name then break end
    act(0)
    done[#done + 1] = name
  end
  local result = history()
  result[key] = done
  return result
end

handlers.undo = function(args)
  return step(args, reaper.Undo_CanUndo2, reaper.Undo_DoUndo2, "undone")
end

handlers.redo = function(args)
  return step(args, reaper.Undo_CanRedo2, reaper.Undo_DoRedo2, "redone")
end
