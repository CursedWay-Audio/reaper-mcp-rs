-- Recording preparation tools: click sources derived from the project tempo map.
local S, handlers = ...

local require_int, resolve_track, undo = S.require_int, S.resolve_track, S.undo
local plan_click = dofile((debug.getinfo(1, "S").source:sub(2):match("^(.*)[/\\]") or ".") .. "/../click_plan.lua")
local add_initial_marker = dofile((debug.getinfo(1, "S").source:sub(2):match("^(.*)[/\\]") or ".") .. "/../tempo_markers.lua")

local function tempo_markers()
  local result = {}
  for i = 0, reaper.CountTempoTimeSigMarkers(0) - 1 do
    local _, time, _, _, bpm = reaper.GetTempoTimeSigMarker(0, i)
    local numerator, denominator = reaper.TimeMap_GetTimeSigAtTime(0, time)
    result[#result + 1] = {
      quarter_notes = reaper.TimeMap2_timeToQN(0, time),
      bpm = bpm,
      numerator = numerator,
      denominator = denominator,
    }
  end
  local numerator, denominator = reaper.TimeMap_GetTimeSigAtTime(0, 0)
  local effective_bpm = reaper.TimeMap2_GetDividedBpmAtTime(0, 0)
  return add_initial_marker(result, {
    quarter_notes = 0,
    bpm = effective_bpm * 4 / denominator,
    numerator = numerator,
    denominator = denominator,
  })
end

handlers.create_click_track = function(args)
  local track = resolve_track(args.track)
  local start_bar = require_int(args.start_bar or 1, "start_bar", 1)
  local bars = require_int(args.bars, "bars", 1, 512)
  local plan = plan_click(tempo_markers(), start_bar, bars)
  local start_qn = plan.notes[1].quarter_note
  local start_time = reaper.TimeMap2_QNToTime(0, start_qn)
  local end_time = reaper.TimeMap2_QNToTime(0, plan.end_quarter_note)
  return undo("create click track", function()
    local item = reaper.CreateNewMIDIItemInProj(track, start_time, end_time, false)
    if not item then error("REAPER could not create the click MIDI item", 0) end
    local take = reaper.GetActiveTake(item)
    if not take then error("REAPER could not create the click MIDI take", 0) end
    for _, note in ipairs(plan.notes) do
      local note_start = reaper.MIDI_GetPPQPosFromProjQN(take, note.quarter_note)
      local note_end = reaper.MIDI_GetPPQPosFromProjQN(take, note.quarter_note + 0.1)
      reaper.MIDI_InsertNote(take, false, false, note_start, note_end, 9,
        note.accent and 76 or 37, note.accent and 112 or 88, true)
    end
    reaper.MIDI_Sort(take)
    return { start_bar = start_bar, bars = bars, note_count = #plan.notes,
      start_seconds = start_time, end_seconds = end_time }
  end)
end

local get_track_name = S.get_track_name

-- The fixed item lanes of a track (REAPER 7): which play and which items lie on each.
local function describe_lanes(track, index)
  if reaper.GetMediaTrackInfo_Value(track, "I_FREEMODE") ~= 2 then
    error("track " .. index .. " has no fixed item lanes; explode_takes with mode lanes makes them", 0)
  end
  local lanes = {}
  for lane = 0, reaper.GetMediaTrackInfo_Value(track, "I_NUMFIXEDLANES") - 1 do
    local _, name = reaper.GetSetMediaTrackInfo_String(track, "P_LANENAME:" .. math.floor(lane), "", false)
    lanes[#lanes + 1] = {
      lane = math.floor(lane),
      name = name,
      plays = reaper.GetMediaTrackInfo_Value(track, "C_LANEPLAYS:" .. math.floor(lane)) > 0,
      items = {},
    }
  end
  for i = 0, reaper.CountTrackMediaItems(track) - 1 do
    local item = reaper.GetTrackMediaItem(track, i)
    local lane = lanes[math.floor(reaper.GetMediaItemInfo_Value(item, "I_FIXEDLANE")) + 1]
    if lane then lane.items[#lane.items + 1] = i end
  end
  return { track = index, lanes = lanes }
end

handlers.list_track_lanes = function(args)
  local track, index = resolve_track(args.track)
  return describe_lanes(track, index)
end

handlers.select_comp_lane = function(args)
  local track, index = resolve_track(args.track)
  local count = #describe_lanes(track, index).lanes
  local lane = require_int(args.lane, "lane", 0)
  if lane >= count then error("lane " .. lane .. " is out of range: the track has " .. count .. " lanes", 0) end
  return undo("select comp lane", function()
    -- 1 plays this lane alone.
    reaper.SetMediaTrackInfo_Value(track, "C_LANEPLAYS:" .. lane, 1)
    reaper.UpdateTimeline()
    return describe_lanes(track, index)
  end)
end

-- "Record: Set record mode to normal" and "... to time selection auto-punch".
local RECORD_NORMAL, RECORD_PUNCH = 40252, 40076

local function record_range(args)
  local start, stop = args.start_seconds, args.end_seconds
  if args.start_bar ~= nil or args.end_bar ~= nil then
    if start ~= nil or stop ~= nil then error("give the range in bars or in seconds, not both", 0) end
    local first = require_int(args.start_bar, "start_bar", 1)
    local last = require_int(args.end_bar, "end_bar", first + 1)
    start = reaper.TimeMap2_beatsToTime(0, 0, first - 1)
    stop = reaper.TimeMap2_beatsToTime(0, 0, last - 1)
  end
  if type(start) ~= "number" or type(stop) ~= "number" or start < 0 or stop <= start then
    error("give a start and a later end (start_seconds and end_seconds, or start_bar and end_bar)", 0)
  end
  return start, stop
end

-- Sets up what a recording of one range needs; it does not start recording.
handlers.set_record_range = function(args)
  if args.mode ~= "punch" and args.mode ~= "loop" then error("mode must be punch or loop", 0) end
  local start, stop = record_range(args)
  local lead = args.lead_in_seconds or 0
  if type(lead) ~= "number" or lead < 0 then error("lead_in_seconds must be 0 or more", 0) end
  local loop = args.mode == "loop"
  reaper.GetSet_LoopTimeRange(true, false, start, stop, false)
  reaper.GetSet_LoopTimeRange(true, true, start, stop, false)
  reaper.GetSetRepeat(loop and 1 or 0)
  reaper.Main_OnCommand(loop and RECORD_NORMAL or RECORD_PUNCH, 0)
  local cursor = math.max(0, start - (loop and 0 or lead))
  reaper.SetEditCurPos(cursor, true, false)
  local armed = {}
  for i = 0, reaper.CountTracks(0) - 1 do
    local track = reaper.GetTrack(0, i)
    if reaper.GetMediaTrackInfo_Value(track, "I_RECARM") ~= 0 then armed[#armed + 1] = get_track_name(track) end
  end
  local warnings = {}
  if #armed == 0 then warnings[1] = "no track is armed: arm one with set_track before recording" end
  return {
    start_seconds = start,
    end_seconds = stop,
    cursor_seconds = cursor,
    record_mode = loop and "normal" or "time_selection_punch",
    ["repeat"] = loop,
    armed_tracks = armed,
    warnings = warnings,
  }
end
