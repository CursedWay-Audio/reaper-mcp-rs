-- Reading an item's or a track's audio through REAPER's audio accessors, for analysis without a
-- render. Loaded by reaper_mcp_handlers.lua with the shared helpers and the handlers table.

local S, handlers = ...

local require_int, resolve_track = S.require_int, S.resolve_track

-- Longest range one call reads; longer ones need start_seconds and end_seconds.
local MAX_SECONDS = 1800
-- Frames read from the accessor at a time, and samples packed per string.pack call.
local BLOCK, PACK = 4096, 256

-- Writes count frames from the accessor as little-endian 32-bit floats, channels interleaved.
local function write_samples(accessor, path, rate, channels, from, count)
  local out = io.open(path, "wb")
  if not out then error("cannot write " .. path, 0) end
  local buffer = reaper.new_array(BLOCK * channels)
  local done = 0
  local ok, problem = pcall(function()
    while done < count do
      local frames = math.min(BLOCK, count - done)
      buffer.clear()
      if reaper.GetAudioAccessorSamples(accessor, rate, channels, from + done / rate, frames, buffer) < 0 then
        error("REAPER could not read the audio", 0)
      end
      local values = buffer.table(1, frames * channels)
      for i = 1, #values, PACK do
        local last = math.min(i + PACK - 1, #values)
        out:write(string.pack("<" .. string.rep("f", last - i + 1), table.unpack(values, i, last)))
      end
      done = done + frames
    end
  end)
  out:close()
  if not ok then error(problem, 0) end
end

-- args: track, optional item (its active take; seconds count from the item start, else they are
-- project time), start_seconds, end_seconds, sample_rate, file (where the samples go).
handlers.read_audio = function(args)
  if type(args.file) ~= "string" or args.file == "" then error("file must be a non-empty string", 0) end
  local track, track_index = resolve_track(args.track)
  local accessor, channels, offset
  local result = { track = track_index }
  if args.item ~= nil then
    result.item = require_int(args.item, "item", 0)
    local item = reaper.GetTrackMediaItem(track, result.item)
    if not item then error("item index is out of range", 0) end
    local take = reaper.GetActiveTake(item)
    if not take then error("the item has no active take", 0) end
    if reaper.TakeIsMIDI(take) then
      error("the item's active take is MIDI: analyse the track it plays on, or render it", 0)
    end
    local source = reaper.GetMediaItemTake_Source(take)
    channels = math.max(1, math.min(2, source and reaper.GetMediaSourceNumChannels(source) or 2))
    accessor = reaper.CreateTakeAudioAccessor(take)
    offset = reaper.GetMediaItemInfo_Value(item, "D_POSITION")
    result.item_position = offset
    result.item_length = reaper.GetMediaItemInfo_Value(item, "D_LENGTH")
    result.source = "item"
  else
    channels = 2
    accessor = reaper.CreateTrackAudioAccessor(track)
    offset = 0
    result.source = "track"
  end
  if not accessor then error("REAPER could not open the audio", 0) end
  local ok, problem = pcall(function()
    local first = reaper.GetAudioAccessorStartTime(accessor)
    local last = reaper.GetAudioAccessorEndTime(accessor)
    local from, to
    if args.item ~= nil then
      from = math.max(first, args.start_seconds or first)
      to = math.min(last, args.end_seconds or last)
    else
      -- A track's accessor spans its items; around them the track is silent, not out of range.
      from = math.max(0, args.start_seconds or 0)
      to = args.end_seconds or last
    end
    if to <= from then error("nothing to read: the range is empty or outside the audio", 0) end
    if to - from > MAX_SECONDS then
      error(string.format("%.0f s is longer than %d s: give start_seconds and end_seconds", to - from, MAX_SECONDS), 0)
    end
    local rate = args.sample_rate
    if not rate or rate <= 0 then rate = reaper.GetSetProjectInfo(0, "PROJECT_SRATE", 0, false) end
    if not rate or rate <= 0 then rate = 48000 end
    rate = math.floor(rate)
    local frames = math.floor((to - from) * rate + 0.5)
    write_samples(accessor, args.file, rate, channels, from, frames)
    result.file, result.sample_rate, result.channels, result.frames = args.file, rate, channels, frames
    result.start_seconds, result.end_seconds = offset + from, offset + to
  end)
  reaper.DestroyAudioAccessor(accessor)
  if not ok then error(problem, 0) end
  return result
end
