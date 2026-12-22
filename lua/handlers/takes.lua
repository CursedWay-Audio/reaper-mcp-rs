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

-- Cuts ranges out of one item: splits at both ends of every range, deletes what lies between and
-- sets the fades of the pieces next to it (#154). args: track, item, cuts = list of
-- { start_seconds, end_seconds, fade_out_seconds, fade_in_seconds } in project time, in order and
-- inside the item (a hair outside is snapped to the item's ends). Cuts are made from the last to the first, so the item stays valid.
handlers.cut_item = function(args)
  local item, track = resolve_item(args), resolve_track(args.track)
  if type(args.cuts) ~= "table" or #args.cuts == 0 then error("cuts must be a non-empty list", 0) end
  local position = reaper.GetMediaItemInfo_Value(item, "D_POSITION")
  local stop = position + reaper.GetMediaItemInfo_Value(item, "D_LENGTH")
  local previous = position
  local EPS = 1e-4
  for _, cut in ipairs(args.cuts) do
    if type(cut) ~= "table" or type(cut.start_seconds) ~= "number" or type(cut.end_seconds) ~= "number" then
      error("every cut needs start_seconds and end_seconds", 0)
    end
    if math.abs(cut.start_seconds - position) < EPS then cut.start_seconds = position end
    if math.abs(cut.end_seconds - stop) < EPS then cut.end_seconds = stop end
    if cut.start_seconds < previous - EPS or cut.end_seconds <= cut.start_seconds or cut.end_seconds > stop then
      error("cuts must be in order, inside the item and not overlap", 0)
    end
    for _, key in ipairs({ "fade_out_seconds", "fade_in_seconds" }) do
      if cut[key] ~= nil and (type(cut[key]) ~= "number" or cut[key] < 0) then
        error(key .. " must be a number of seconds >= 0", 0)
      end
    end
    previous = cut.end_seconds
  end
  return undo("cut item", function()
    local removed = 0
    for i = #args.cuts, 1, -1 do
      local cut = args.cuts[i]
      local right = cut.end_seconds < stop - EPS and reaper.SplitMediaItem(item, cut.end_seconds) or nil
      local middle = item
      if cut.start_seconds > position + EPS then middle = reaper.SplitMediaItem(item, cut.start_seconds) end
      if not middle then error("REAPER could not split the item", 0) end
      if not reaper.DeleteTrackMediaItem(track, middle) then
        error("REAPER could not delete the cut piece", 0)
      end
      removed = removed + (cut.end_seconds - cut.start_seconds)
      if middle ~= item then reaper.SetMediaItemInfo_Value(item, "D_FADEOUTLEN", cut.fade_out_seconds or 0) end
      if right then reaper.SetMediaItemInfo_Value(right, "D_FADEINLEN", cut.fade_in_seconds or 0) end
      stop = cut.start_seconds
    end
    return { cuts = #args.cuts, removed_seconds = removed }
  end)
end

-- Splits one item at positions in project seconds, in order and strictly inside the item (#154).
handlers.split_item = function(args)
  local item = resolve_item(args)
  if type(args.positions) ~= "table" or #args.positions == 0 then error("positions must be a non-empty list", 0) end
  local position = reaper.GetMediaItemInfo_Value(item, "D_POSITION")
  local stop = position + reaper.GetMediaItemInfo_Value(item, "D_LENGTH")
  local previous = position
  for _, time in ipairs(args.positions) do
    if type(time) ~= "number" then error("positions must be numbers of seconds", 0) end
    if time <= previous or time >= stop then error("positions must be in order and inside the item", 0) end
    previous = time
  end
  return undo("split item", function()
    local split = 0
    for i = #args.positions, 1, -1 do
      if not reaper.SplitMediaItem(item, args.positions[i]) then error("REAPER could not split the item", 0) end
      split = split + 1
    end
    return { splits = split, positions = args.positions }
  end)
end

-- An empty take lane has no take object; it is still listed, so the indexes match REAPER's.
local function describe_takes(item)
  local current = reaper.GetMediaItemInfo_Value(item, "I_CURTAKE")
  local takes = {}
  for i = 0, reaper.GetMediaItemNumTakes(item) - 1 do
    local take = reaper.GetMediaItemTake(item, i)
    if take then
      local source = reaper.GetMediaItemTake_Source(take)
      takes[#takes + 1] = {
        index = i,
        name = reaper.GetTakeName(take),
        active = i == current,
        source = source and reaper.GetMediaSourceFileName(source, "") or nil,
      }
    else
      takes[#takes + 1] = { index = i, empty = true, active = i == current }
    end
  end
  return takes
end

handlers.list_takes = function(args)
  return describe_takes(resolve_item(args))
end

-- Action ids are stable across platforms and languages; names are localized, so resolve by id.
local function require_action(command, label)
  local index = 0
  while true do
    local found = reaper.kbd_enumerateActions(0, index)
    if found == 0 then break end
    if found == command then return command end
    index = index + 1
  end
  error("REAPER action " .. command .. " (" .. label .. ") is unavailable", 0)
end

-- Runs an action on the requested item only (and, when select_track is set, on its track only),
-- restoring the project's item and track selection afterwards, also when the action fails.
local function run_action_on_item(item, command, select_track)
  local items, tracks = {}, {}
  for index = 0, reaper.CountMediaItems(0) - 1 do
    local candidate = reaper.GetMediaItem(0, index)
    items[#items + 1] = { item = candidate, selected = reaper.GetMediaItemInfo_Value(candidate, "B_UISEL") }
  end
  if select_track then
    for index = 0, reaper.CountTracks(0) - 1 do
      local track = reaper.GetTrack(0, index)
      tracks[#tracks + 1] = { track = track, selected = reaper.IsTrackSelected(track) }
    end
  end
  local ok, failure = pcall(function()
    for _, entry in ipairs(items) do reaper.SetMediaItemInfo_Value(entry.item, "B_UISEL", 0) end
    reaper.SetMediaItemInfo_Value(item, "B_UISEL", 1)
    if select_track then
      local own = reaper.GetMediaItem_Track(item)
      for _, entry in ipairs(tracks) do reaper.SetTrackSelected(entry.track, entry.track == own) end
    end
    reaper.Main_OnCommand(command, 0)
  end)
  -- The action may add or remove items and tracks; only the ones that were there get a selection back.
  for _, entry in ipairs(items) do
    if reaper.ValidatePtr2(0, entry.item, "MediaItem*") then
      reaper.SetMediaItemInfo_Value(entry.item, "B_UISEL", entry.selected)
    end
  end
  for _, entry in ipairs(tracks) do reaper.SetTrackSelected(entry.track, entry.selected) end
  if not ok then error(failure, 0) end
end

-- Runs an action that adds a take to the requested item only, restoring the project's item selection.
local function add_take_with_action(args, id, label, undo_name, failure_message)
  local item = resolve_item(args)
  local command = require_action(id, label)
  local take_count = reaper.GetMediaItemNumTakes(item)
  return undo(undo_name, function()
    run_action_on_item(item, command)
    if reaper.GetMediaItemNumTakes(item) <= take_count then error(failure_message, 0) end
    reaper.UpdateItemInProject(item)
    return describe_takes(item)
  end)
end

handlers.reverse_items = function(args)
  return add_take_with_action(args, 40270, "Reverse items to new take", "reverse item", "REAPER did not create a reversed take")
end

-- Action 40209 "Apply track/take FX to items": renders the item through its take and track FX into a new take.
handlers.freeze_item_fx = function(args)
  return add_take_with_action(args, 40209, "Apply track/take FX to items", "freeze item FX", "REAPER did not create a frozen take")
end

-- Explode modes: the action, its name and whether it works on the selected track instead of the item.
local EXPLODE = {
  in_place = { 40642, "Take: Explode takes of items in place" },
  in_order = { 40643, "Take: Explode takes of items in order" },
  tracks = { 40224, "Take: Explode takes of items across tracks" },
  lanes = { 42635, "Take: Explode takes on selected tracks to fixed lanes", true },
}

-- Spreads the takes of one item into items of their own (#157): in place, in order, on new tracks
-- or in the fixed lanes of its track (comp lanes). Other items and tracks keep their selection.
handlers.explode_takes = function(args)
  local item = resolve_item(args)
  local mode = EXPLODE[args.mode]
  if not mode then error("mode must be in_place, in_order, tracks or lanes", 0) end
  local command = require_action(mode[1], mode[2])
  local takes = reaper.GetMediaItemNumTakes(item)
  if takes < 2 then error("the item has fewer than two takes", 0) end
  local tracks = reaper.CountTracks(0)
  return undo("explode takes", function()
    run_action_on_item(item, command, mode[3])
    return { mode = args.mode, takes = takes, tracks_added = reaper.CountTracks(0) - tracks }
  end)
end

-- Keeps only the active take of one item (action 40131); returns what is left.
handlers.crop_to_active_take = function(args)
  local item = resolve_item(args)
  local command = require_action(40131, "Take: Crop to active take in items")
  return undo("crop to active take", function()
    run_action_on_item(item, command)
    reaper.UpdateItemInProject(item)
    return describe_takes(item)
  end)
end

-- Glues the chosen items of one track into one new item (action 40362, "Glue items, ignoring time
-- selection": the result is rendered with the takes' FX). Other items keep their selection; the
-- glued item ends up selected. If the action fails, the sources get their selection back.
handlers.glue_items = function(args)
  local track = resolve_track(args.track)
  if type(args.items) ~= "table" or #args.items == 0 then error("items must be a non-empty list", 0) end
  local command = require_action(40362, "Glue items, ignoring time selection")
  local total = reaper.CountTrackMediaItems(track)
  local sources, chosen = {}, {}
  for _, index in ipairs(args.items) do
    local i = require_int(index, "items", 0)
    if i >= total then error("item " .. i .. " is out of range", 0) end
    local item = reaper.GetTrackMediaItem(track, i)
    if not chosen[item] then
      chosen[item] = true
      sources[#sources + 1] = item
    end
  end
  local others, before = {}, {}
  for _, item in ipairs(sources) do before[#before + 1] = { item = item, selected = reaper.GetMediaItemInfo_Value(item, "B_UISEL") } end
  for index = 0, reaper.CountMediaItems(0) - 1 do
    local item = reaper.GetMediaItem(0, index)
    if not chosen[item] then others[#others + 1] = { item = item, selected = reaper.GetMediaItemInfo_Value(item, "B_UISEL") } end
  end
  return undo("glue items", function()
    local glued
    local ok, failure = pcall(function()
      for _, entry in ipairs(others) do reaper.SetMediaItemInfo_Value(entry.item, "B_UISEL", 0) end
      for _, item in ipairs(sources) do reaper.SetMediaItemInfo_Value(item, "B_UISEL", 1) end
      reaper.Main_OnCommand(command, 0)
      -- Only the glued item is selected now; read it before the other selection comes back.
      for index = 0, reaper.CountTrackMediaItems(track) - 1 do
        local item = reaper.GetTrackMediaItem(track, index)
        if reaper.GetMediaItemInfo_Value(item, "B_UISEL") == 1 then
          if glued then error("REAPER glued more than one item", 0) end
          glued = { item = index, handle = item }
        end
      end
    end)
    for _, entry in ipairs(others) do
      reaper.SetMediaItemInfo_Value(entry.item, "B_UISEL", entry.selected)
    end
    if not ok or not glued then
      for _, entry in ipairs(before) do
        reaper.SetMediaItemInfo_Value(entry.item, "B_UISEL", entry.selected)
      end
      if not ok then error(failure, 0) end
      error("REAPER did not create a glued item", 0)
    end
    return {
      item = glued.item,
      items_glued = #sources,
      position = reaper.GetMediaItemInfo_Value(glued.handle, "D_POSITION"),
      length = reaper.GetMediaItemInfo_Value(glued.handle, "D_LENGTH"),
    }
  end)
end

-- Adds a take playing another file; the active take stays unless activate is true.
handlers.add_take = function(args)
  local item = resolve_item(args)
  if type(args.path) ~= "string" or not file_exists(args.path) then
    error("path must be the path of an existing audio file", 0)
  end
  return undo("add take", function()
    -- The active lane by index: GetActiveTake returns nothing for an empty take lane.
    local previous = reaper.GetMediaItemNumTakes(item) > 0
      and reaper.GetMediaItemInfo_Value(item, "I_CURTAKE") or nil
    local source = reaper.PCM_Source_CreateFromFile(args.path)
    if not source then error("REAPER could not read the file", 0) end
    local take = reaper.AddTakeToMediaItem(item)
    reaper.SetMediaItemTake_Source(take, source)
    if args.activate == true or not previous then
      reaper.SetActiveTake(take)
    else
      reaper.SetMediaItemInfo_Value(item, "I_CURTAKE", previous)
    end
    reaper.UpdateItemInProject(item)
    return describe_takes(item)
  end)
end

-- Chosen by lane index, so an empty take lane (no take object) can be made active too.
handlers.set_active_take = function(args)
  local item = resolve_item(args)
  local index = require_int(args.take, "take", 0)
  if index >= reaper.GetMediaItemNumTakes(item) then error("take index is out of range", 0) end
  return undo("set active take", function()
    reaper.SetMediaItemInfo_Value(item, "I_CURTAKE", index)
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
