-- Reading an item's or a track's audio through REAPER's audio accessors, for analysis without a
-- render. Loaded by reaper_mcp_handlers.lua with the shared helpers and the handlers table.

local S, handlers = ...

local bring_online, require_int, resolve_track = S.bring_online, S.require_int, S.resolve_track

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

-- Mutes the track's other items that sound during the item and returns them. The track's accessor
-- mixes every item under the range, whatever lane it is on, so only unmuted neighbours can be left.
local function mute_neighbours(track, item, from, to)
  local muted = {}
  for i = 0, reaper.CountTrackMediaItems(track) - 1 do
    local other = reaper.GetTrackMediaItem(track, i)
    local position = reaper.GetMediaItemInfo_Value(other, "D_POSITION")
    if other ~= item and position < to
      and position + reaper.GetMediaItemInfo_Value(other, "D_LENGTH") > from
      and reaper.GetMediaItemInfo_Value(other, "B_MUTE") == 0 then
      reaper.SetMediaItemInfo_Value(other, "B_MUTE", 1)
      muted[#muted + 1] = other
    end
  end
  return muted
end

-- Mutes the items on fixed lanes that do not play and returns them: they are not heard, but the
-- track's accessor mixes them in all the same.
local function mute_silent_lanes(track)
  local muted = {}
  if reaper.GetMediaTrackInfo_Value(track, "I_FREEMODE") ~= 2 then return muted end
  for i = 0, reaper.CountTrackMediaItems(track) - 1 do
    local item = reaper.GetTrackMediaItem(track, i)
    local lane = math.floor(reaper.GetMediaItemInfo_Value(item, "I_FIXEDLANE"))
    if reaper.GetMediaTrackInfo_Value(track, "C_LANEPLAYS:" .. lane) == 0
      and reaper.GetMediaItemInfo_Value(item, "B_MUTE") == 0 then
      reaper.SetMediaItemInfo_Value(item, "B_MUTE", 1)
      muted[#muted + 1] = item
    end
  end
  return muted
end

-- args: track, optional item (its active take; seconds count from the item start, else they are
-- project time), start_seconds, end_seconds, sample_rate, file (where the samples go).
handlers.read_audio = function(args)
  if type(args.file) ~= "string" or args.file == "" then error("file must be a non-empty string", 0) end
  local track, track_index = resolve_track(args.track)
  local channels, offset, item
  local result = { track = track_index }
  if args.item ~= nil then
    result.item = require_int(args.item, "item", 0)
    item = reaper.GetTrackMediaItem(track, result.item)
    if not item then error("item index is out of range", 0) end
    local take = reaper.GetActiveTake(item)
    if not take then error("the item has no active take", 0) end
    if reaper.TakeIsMIDI(take) then
      error("the item's active take is MIDI: analyse the track it plays on, or render it", 0)
    end
    local source = reaper.GetMediaItemTake_Source(take)
    channels = math.max(1, math.min(2, source and reaper.GetMediaSourceNumChannels(source) or 2))
    offset = reaper.GetMediaItemInfo_Value(item, "D_POSITION")
    result.item_position = offset
    result.item_length = reaper.GetMediaItemInfo_Value(item, "D_LENGTH")
    result.source = "item"
  else
    channels = 2
    offset = 0
    result.source = "track"
  end
  -- An item is read through its track's accessor too: a take's accessor gives the raw source,
  -- without take FX, take volume or pan.
  local muted
  if item then
    muted = mute_neighbours(track, item, offset, offset + result.item_length)
  else
    muted = mute_silent_lanes(track)
  end
  -- Before the accessor opens the audio: an offline source would read as silence.
  local heard = {}
  if item then
    heard[1] = item
  else
    for i = 0, reaper.CountTrackMediaItems(track) - 1 do
      local other = reaper.GetTrackMediaItem(track, i)
      if reaper.GetMediaItemInfo_Value(other, "B_MUTE") == 0 then heard[#heard + 1] = other end
    end
  end
  result.brought_online = bring_online(heard)
  local accessor = reaper.CreateTrackAudioAccessor(track)
  local ok, problem = pcall(function()
    if not accessor then error("REAPER could not open the audio", 0) end
    local last = reaper.GetAudioAccessorEndTime(accessor)
    local from, to
    if item then
      from = offset + math.max(0, args.start_seconds or 0)
      to = offset + math.min(result.item_length, args.end_seconds or result.item_length)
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
    result.start_seconds, result.end_seconds = from, to
  end)
  if accessor then reaper.DestroyAudioAccessor(accessor) end
  for _, other in ipairs(muted) do reaper.SetMediaItemInfo_Value(other, "B_MUTE", 0) end
  if not ok then error(problem, 0) end
  return result
end
