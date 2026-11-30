-- Splitting items, takes, stretch markers and take markers.
-- Loaded by reaper_mcp_handlers.lua with the shared helpers and the handlers table.

local S, handlers = ...

local bbt, file_exists, require_int, resolve_track, undo = S.bbt, S.file_exists, S.require_int, S.resolve_track, S.undo

local function resolve_item(args)
  local track = resolve_track(args.track)
  local index = require_int(args.item, "item", 0)
  local item = reaper.GetTrackMediaItem(track, index)
  if not item then error("item index is out of range", 0) end
  return item
end

local function active_take(item)
  local take = reaper.GetActiveTake(item)
  if not take then error("the item has no active take", 0) end
  return take
end

-- "#rrggbb" to REAPER's native custom color; nil keeps the default color.
local function native_color(hex, field)
  if hex == nil then return 0 end
  local r, g, b = tostring(hex):match("^#?(%x%x)(%x%x)(%x%x)$")
  if not r then error(field .. " must be a hex string like #ff8800", 0) end
  return reaper.ColorToNative(tonumber(r, 16), tonumber(g, 16), tonumber(b, 16)) | 0x1000000
end

-- Splits every item of the given tracks that crosses the position (seconds, or bar and beat).
handlers.split_items = function(args)
  if type(args.tracks) ~= "table" or #args.tracks == 0 then error("tracks must be a non-empty list", 0) end
  local time = args.seconds
  if args.bar ~= nil then
    time = reaper.TimeMap2_beatsToTime(0, (args.beat or 1) - 1, require_int(args.bar, "bar", 1) - 1)
  end
  if type(time) ~= "number" then error("give bar (and beat) or seconds", 0) end
  local tracks = {}
  for _, index in ipairs(args.tracks) do tracks[#tracks + 1] = resolve_track(index, "tracks") end
  return undo("split items", function()
    local split = 0
    for _, track in ipairs(tracks) do
      local crossing = {}
      for i = 0, reaper.CountTrackMediaItems(track) - 1 do
        local item = reaper.GetTrackMediaItem(track, i)
        local start = reaper.GetMediaItemInfo_Value(item, "D_POSITION")
        local stop = start + reaper.GetMediaItemInfo_Value(item, "D_LENGTH")
        if time > start and time < stop then crossing[#crossing + 1] = item end
      end
      for _, item in ipairs(crossing) do
        if reaper.SplitMediaItem(item, time) then split = split + 1 end
      end
    end
    return { split = split, position = time, position_bbt = bbt(time) }
  end)
end

local function describe_takes(item)
  local active = reaper.GetActiveTake(item)
  local takes = {}
  for i = 0, reaper.GetMediaItemNumTakes(item) - 1 do
    local take = reaper.GetMediaItemTake(item, i)
    local source = reaper.GetMediaItemTake_Source(take)
    takes[#takes + 1] = {
      index = i,
      name = reaper.GetTakeName(take),
      active = take == active,
      source = source and reaper.GetMediaSourceFileName(source, "") or nil,
    }
  end
  return takes
end

handlers.list_takes = function(args)
  return describe_takes(resolve_item(args))
end

-- Adds a take playing another file; the active take stays unless activate is true.
handlers.add_take = function(args)
  local item = resolve_item(args)
  if type(args.path) ~= "string" or not file_exists(args.path) then
    error("path must be the path of an existing audio file", 0)
  end
  return undo("add take", function()
    local previous = reaper.GetActiveTake(item)
    local source = reaper.PCM_Source_CreateFromFile(args.path)
    if not source then error("REAPER could not read the file", 0) end
    local take = reaper.AddTakeToMediaItem(item)
    reaper.SetMediaItemTake_Source(take, source)
    if args.activate == true or not previous then
      reaper.SetActiveTake(take)
    else
      reaper.SetActiveTake(previous)
    end
    reaper.UpdateItemInProject(item)
    return describe_takes(item)
  end)
end

handlers.set_active_take = function(args)
  local item = resolve_item(args)
  local take = reaper.GetMediaItemTake(item, require_int(args.take, "take", 0))
  if not take then error("take index is out of range", 0) end
  return undo("set active take", function()
    reaper.SetActiveTake(take)
    reaper.UpdateItemInProject(item)
    return describe_takes(item)
  end)
end

-- Stretch markers of the active take: position on the item, and the source position it plays there.
local function list_stretch(take)
  local markers = {}
  for i = 0, reaper.GetTakeNumStretchMarkers(take) - 1 do
    local _, position, source_position = reaper.GetTakeStretchMarker(take, i)
    markers[#markers + 1] = { index = i, position = position, source_position = source_position }
  end
  return markers
end

handlers.list_stretch_markers = function(args)
  return list_stretch(active_take(resolve_item(args)))
end

-- Replaces the stretch markers of the active take; an empty list removes them all.
handlers.set_stretch_markers = function(args)
  local item = resolve_item(args)
  local take = active_take(item)
  if type(args.markers) ~= "table" then error("markers must be a list", 0) end
  for i, marker in ipairs(args.markers) do
    if type(marker.position) ~= "number" or marker.position < 0 then
      error("marker " .. i .. ": position must be a number of seconds >= 0", 0)
    end
  end
  return undo("set stretch markers", function()
    local count = reaper.GetTakeNumStretchMarkers(take)
    if count > 0 then reaper.DeleteTakeStretchMarkers(take, 0, count) end
    for _, marker in ipairs(args.markers) do
      reaper.SetTakeStretchMarker(take, -1, marker.position, marker.source_position)
    end
    reaper.UpdateItemInProject(item)
    return list_stretch(take)
  end)
end

-- Take markers: named points in the source of the active take.
local function list_take_markers(take)
  local markers = {}
  for i = 0, reaper.GetNumTakeMarkers(take) - 1 do
    local source_position, name, color = reaper.GetTakeMarker(take, i)
    markers[#markers + 1] = { index = i, source_position = source_position, name = name, color = color }
  end
  return markers
end

handlers.list_take_markers = function(args)
  return list_take_markers(active_take(resolve_item(args)))
end

-- Replaces the take markers of the active take; an empty list removes them all.
handlers.set_take_markers = function(args)
  local item = resolve_item(args)
  local take = active_take(item)
  if type(args.markers) ~= "table" then error("markers must be a list", 0) end
  local colors = {}
  for i, marker in ipairs(args.markers) do
    if type(marker.source_position) ~= "number" or marker.source_position < 0 then
      error("marker " .. i .. ": source_position must be a number of seconds >= 0", 0)
    end
    colors[i] = native_color(marker.color, "marker " .. i .. ": color")
  end
  return undo("set take markers", function()
    for i = reaper.GetNumTakeMarkers(take) - 1, 0, -1 do reaper.DeleteTakeMarker(take, i) end
    for i, marker in ipairs(args.markers) do
      reaper.SetTakeMarker(take, -1, marker.name or "", marker.source_position, colors[i])
    end
    reaper.UpdateItemInProject(item)
    return list_take_markers(take)
  end)
end
