-- Global automation override, track groups and selection.
-- Loaded by reaper_mcp_handlers.lua with the shared helpers and the handlers table.

local S, handlers = ...

local require_int, resolve_track, undo = S.require_int, S.resolve_track, S.undo

local OVERRIDES = { [-1] = "none", [0] = "trim_read", "read", "touch", "write", "latch", "bypass" }

handlers.set_global_automation_override = function(args)
  local mode
  for value, name in pairs(OVERRIDES) do
    if name == args.mode then mode = value end
  end
  if mode == nil then error("mode must be none, trim_read, read, touch, write, latch or bypass", 0) end
  reaper.SetGlobalAutomationOverride(mode)
  return { global_automation_override = OVERRIDES[reaper.GetGlobalAutomationOverride()] }
end

-- Group parameters and REAPER's group names; each has a _LEAD and a _FOLLOW flag set.
local GROUP_PARAMS = { media_edit = "MEDIA_EDIT", volume = "VOLUME", volume_vca = "VOLUME_VCA", pan = "PAN",
  width = "WIDTH", mute = "MUTE", solo = "SOLO", record_arm = "RECARM", polarity = "POLARITY",
  automation_mode = "AUTOMODE" }
local PARAM_LIST = "media_edit, volume, volume_vca, pan, width, mute, solo, record_arm, polarity, automation_mode"

-- Groups 1-32 live in one bit field, 33-64 in the "high" one.
local function membership(track, flag, group, set)
  local fn = group > 32 and reaper.GetSetTrackGroupMembershipHigh or reaper.GetSetTrackGroupMembership
  local bit = 1 << ((group - 1) % 32)
  if set == nil then return fn(track, flag, 0, 0) & bit ~= 0 end
  fn(track, flag, bit, set and bit or 0)
end

handlers.set_track_group = function(args)
  local track = resolve_track(args.track)
  local group = args.group
  if type(group) ~= "number" or group % 1 ~= 0 or group < 1 or group > 64 then error("group must be from 1 to 64", 0) end
  if type(args.params) ~= "table" or #args.params == 0 then error("params must be a non-empty list", 0) end
  for _, param in ipairs(args.params) do
    if not GROUP_PARAMS[param] then error("params must be from " .. PARAM_LIST, 0) end
  end
  local role = args.role or "both"
  if role ~= "lead" and role ~= "follow" and role ~= "both" then error("role must be lead, follow or both", 0) end
  local member = args.member ~= false
  return undo("set track group", function()
    for _, param in ipairs(args.params) do
      if role ~= "follow" then membership(track, GROUP_PARAMS[param] .. "_LEAD", group, member) end
      if role ~= "lead" then membership(track, GROUP_PARAMS[param] .. "_FOLLOW", group, member) end
    end
    return handlers.get_track_groups({ track = args.track })
  end)
end

-- The groups a track belongs to, with the parameters it leads and follows in each.
handlers.get_track_groups = function(args)
  local track, index = resolve_track(args.track)
  local names = {}
  for param in pairs(GROUP_PARAMS) do names[#names + 1] = param end
  table.sort(names)
  local groups = {}
  for group = 1, 64 do
    local lead, follow = {}, {}
    for _, param in ipairs(names) do
      if membership(track, GROUP_PARAMS[param] .. "_LEAD", group) then lead[#lead + 1] = param end
      if membership(track, GROUP_PARAMS[param] .. "_FOLLOW", group) then follow[#follow + 1] = param end
    end
    if #lead > 0 or #follow > 0 then groups[#groups + 1] = { group = group, lead = lead, follow = follow } end
  end
  return { track = index, groups = groups }
end

-- Selection: some REAPER actions work on the selected tracks or items.
handlers.select_tracks = function(args)
  if type(args.tracks) ~= "table" then error("tracks must be a list", 0) end
  local wanted = {}
  for _, index in ipairs(args.tracks) do wanted[#wanted + 1] = resolve_track(index, "tracks") end
  if args.add ~= true then
    for i = 0, reaper.CountTracks(0) - 1 do reaper.SetTrackSelected(reaper.GetTrack(0, i), false) end
  end
  for _, track in ipairs(wanted) do reaper.SetTrackSelected(track, true) end
  return handlers.get_selection()
end

handlers.select_items = function(args)
  if type(args.items) ~= "table" then error("items must be a list of {track, item}", 0) end
  local wanted = {}
  for i, ref in ipairs(args.items) do
    local item = reaper.GetTrackMediaItem(resolve_track(ref.track), require_int(ref.item, "item", 0))
    if not item then error("item " .. i .. " is out of range", 0) end
    wanted[#wanted + 1] = item
  end
  if args.add ~= true then reaper.SelectAllMediaItems(0, false) end
  for _, item in ipairs(wanted) do reaper.SetMediaItemSelected(item, true) end
  reaper.UpdateArrange()
  return handlers.get_selection()
end

handlers.get_selection = function()
  local tracks, items = {}, {}
  for t = 0, reaper.CountTracks(0) - 1 do
    local track = reaper.GetTrack(0, t)
    if reaper.IsTrackSelected(track) then tracks[#tracks + 1] = t end
    for i = 0, reaper.CountTrackMediaItems(track) - 1 do
      if reaper.IsMediaItemSelected(reaper.GetTrackMediaItem(track, i)) then items[#items + 1] = { track = t, item = i } end
    end
  end
  return { tracks = tracks, items = items }
end
