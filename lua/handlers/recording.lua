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
