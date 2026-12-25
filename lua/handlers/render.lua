-- Render settings, stems and variants.
-- Loaded by reaper_mcp_handlers.lua with the shared helpers and the handlers table.

local S, handlers = ...

local bring_online, file_exists, get_project_string, get_track_name, project_path, render_state, require_int, resolve_track, set_project_string, track_index_of = S.bring_online, S.file_exists, S.get_project_string, S.get_track_name, S.project_path, S.render_state, S.require_int, S.resolve_track, S.set_project_string, S.track_index_of

-- Render formats as REAPER takes them: a base64 render configuration, or the four-letter code of
-- a format for its default settings.
local RENDER_FORMATS = {
  pcm16 = "ZXZhdxAAAAABAA==",
  pcm24 = "ZXZhdxgAAAABAA==",
  float32 = "ZXZhdyAAAAADAA==",
  flac = "calf",
}

local MP3_BITRATES = { 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320 }
local MP3_DEFAULT_KBPS = 128 -- REAPER's own default
-- Every tail bound flag: whatever the render covers gets the tail.
local TAIL_ALL_BOUNDS = 63

local BASE64 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"

local function base64(data)
  local out = {}
  for i = 1, #data, 3 do
    local a, b, c = data:byte(i, i + 2)
    local n = (a << 16) | ((b or 0) << 8) | (c or 0)
    for k = 1, 4 do
      local index = (n >> (24 - 6 * k)) & 63
      local used = k <= 2 or (k == 3 and b) or (k == 4 and c)
      out[#out + 1] = used and BASE64:sub(index + 1, index + 1) or "="
    end
  end
  return table.concat(out)
end

-- REAPER's MP3 configuration: the code, the bit rate and its default values for the rest.
local function mp3_config(kbps)
  return base64(string.pack("<c4i4i4i4i4i4i4i4", "l3pm", kbps, 0, 2, -1, 4, 128, 0))
end

-- Fails on output arguments that cannot be rendered, before anything is changed.
local function check_output(args)
  local rate = args.sample_rate
  if rate ~= nil and (type(rate) ~= "number" or math.type(math.tointeger(rate)) ~= "integer" or rate < 8000 or rate > 768000) then
    error("sample_rate must be a whole number of Hz between 8000 and 768000", 0)
  end
  if args.bitrate_kbps ~= nil then
    if args.format ~= "mp3" then error("bitrate_kbps is only for mp3", 0) end
    local known = false
    for _, kbps in ipairs(MP3_BITRATES) do known = known or kbps == args.bitrate_kbps end
    if not known then error("bitrate_kbps must be one of " .. table.concat(MP3_BITRATES, ", "), 0) end
  end
  if args.tail_seconds ~= nil and (type(args.tail_seconds) ~= "number" or args.tail_seconds < 0) then
    error("tail_seconds must be a number of 0 or more", 0)
  end
end

-- Applies the format, tail and channel count the arguments name and returns a function that
-- restores the previous ones.
local function use_render_output(args)
  local restore = {}
  -- Some formats (MP3) set the render sample rate, and so does REAPER itself when it renders a
  -- project whose rate is not in force, so it is always put back.
  local saved_rate = reaper.GetSetProjectInfo(0, "RENDER_SRATE", 0, false)
  restore[#restore + 1] = function() reaper.GetSetProjectInfo(0, "RENDER_SRATE", saved_rate, true) end
  local function set_number(key, value)
    local before = reaper.GetSetProjectInfo(0, key, 0, false)
    reaper.GetSetProjectInfo(0, key, value, true)
    restore[#restore + 1] = function() reaper.GetSetProjectInfo(0, key, before, true) end
  end
  if args.format ~= nil then
    local code = args.format == "mp3" and mp3_config(math.floor(args.bitrate_kbps or MP3_DEFAULT_KBPS))
      or RENDER_FORMATS[args.format] or args.format
    local before = get_project_string("RENDER_FORMAT")
    set_project_string("RENDER_FORMAT", code)
    restore[#restore + 1] = function() set_project_string("RENDER_FORMAT", before) end
  end
  if args.sample_rate then set_number("RENDER_SRATE", args.sample_rate) end
  if args.mono == true then set_number("RENDER_CHANNELS", 1) end
  if args.tail_seconds ~= nil then
    set_number("RENDER_TAILFLAG", args.tail_seconds > 0 and TAIL_ALL_BOUNDS or 0)
    set_number("RENDER_TAILMS", math.floor(args.tail_seconds * 1000 + 0.5))
  end
  return function()
    for i = #restore, 1, -1 do restore[i]() end
  end
end

-- Sets a custom render range (seconds) when both start and end are given; returns a function
-- that restores the previous bounds.
local function use_render_range(args)
  local before_flag = reaper.GetSetProjectInfo(0, "RENDER_BOUNDSFLAG", 0, false)
  local before_start = reaper.GetSetProjectInfo(0, "RENDER_STARTPOS", 0, false)
  local before_end = reaper.GetSetProjectInfo(0, "RENDER_ENDPOS", 0, false)
  if args.start_seconds ~= nil and args.end_seconds ~= nil then
    if type(args.start_seconds) ~= "number" or type(args.end_seconds) ~= "number"
        or args.start_seconds < 0 or args.end_seconds <= args.start_seconds then
      error("start_seconds and end_seconds must be numbers with 0 <= start < end")
    end
    reaper.GetSetProjectInfo(0, "RENDER_BOUNDSFLAG", 0, true) -- custom time range
    reaper.GetSetProjectInfo(0, "RENDER_STARTPOS", args.start_seconds, true)
    reaper.GetSetProjectInfo(0, "RENDER_ENDPOS", args.end_seconds, true)
  else
    reaper.GetSetProjectInfo(0, "RENDER_BOUNDSFLAG", 1, true) -- entire project
  end
  return function()
    reaper.GetSetProjectInfo(0, "RENDER_BOUNDSFLAG", before_flag, true)
    reaper.GetSetProjectInfo(0, "RENDER_STARTPOS", before_start, true)
    reaper.GetSetProjectInfo(0, "RENDER_ENDPOS", before_end, true)
  end
end

handlers.get_render_settings = function()
  local state = render_state()
  state.format = get_project_string("RENDER_FORMAT")
  return state
end

-- Safety checks ---------------------------------------------------------------------------------
-- A render never fails on an offline or missing source: it writes silence for it. These helpers
-- find such items before the render, and keep the project tab clean after it.

-- The tracks that feed a render of `wanted` (a list of tracks): their children and, until nothing
-- more is found, the tracks that send to any of them.
local function feeding_tracks(wanted)
  local set = {}
  for _, track in ipairs(wanted) do set[track] = true end
  local changed = true
  while changed do
    changed = false
    for i = 0, reaper.CountTracks(0) - 1 do
      local track = reaper.GetTrack(0, i)
      local parent = reaper.GetParentTrack(track)
      if not set[track] and parent and set[parent] then set[track] = true changed = true end
      if set[track] then
        for n = 0, reaper.GetTrackNumSends(track, -1) - 1 do
          local source = reaper.GetTrackSendInfo_Value(track, -1, n, "P_SRCTRACK")
          if source and not set[source] then set[source] = true changed = true end
        end
      end
    end
  end
  return set
end

local function reaches_master(track)
  return reaper.GetMediaTrackInfo_Value(track, "B_MUTE") == 0
    and (reaper.GetMediaTrackInfo_Value(track, "B_MAINSEND") ~= 0 or reaper.GetTrackNumSends(track, 0) > 0)
end

-- The items that are heard in a render of `tracks` (a set; nil = every track), with their track and
-- index. Muted items are skipped: they add nothing to the render. For the master mix (tracks = nil)
-- muted tracks and tracks that reach nothing are skipped too, and so are items outside
-- [range_start, range_end] when given.
local function heard_items(tracks, range_start, range_end)
  local heard = {}
  for t = 0, reaper.CountTracks(0) - 1 do
    local track = reaper.GetTrack(0, t)
    if (tracks == nil and reaches_master(track)) or (tracks ~= nil and tracks[track]) then
      for i = 0, reaper.CountTrackMediaItems(track) - 1 do
        local item = reaper.GetTrackMediaItem(track, i)
        local position = reaper.GetMediaItemInfo_Value(item, "D_POSITION")
        if (range_end == nil or position < range_end)
          and (range_start == nil or position + reaper.GetMediaItemInfo_Value(item, "D_LENGTH") > range_start)
          and reaper.GetMediaItemInfo_Value(item, "B_MUTE") == 0 then
          heard[#heard + 1] = { item = item, track = track, index = i }
        end
      end
    end
  end
  return heard
end

-- A render skips an FX that is offline. Returns a warning for each one on the chains a render of
-- `tracks` goes through (a set, the master track included if rendered; nil = the master mix), containers and take FX of heard items included.
local function offline_fx_warnings(tracks, range_start, range_end)
  local warnings = {}
  local function warn(name, where)
    warnings[#warnings + 1] = "FX '" .. name .. "' on " .. where .. " is offline: the render goes without it"
  end
  local function check_track(track, index)
    local where = "track " .. index .. " '" .. get_track_name(track) .. "'"
    local function check(address)
      if reaper.TrackFX_GetOffline(track, address) then warn(select(2, reaper.TrackFX_GetFXName(track, address, "")), where) end
      local found, count = reaper.TrackFX_GetNamedConfigParm(track, address, "container_count")
      if not found then return end
      for child = 0, (tonumber(count) or 0) - 1 do
        local has, inner = reaper.TrackFX_GetNamedConfigParm(track, address, "container_item." .. child)
        if has then check(tonumber(inner)) end
      end
    end
    for fx = 0, reaper.TrackFX_GetCount(track) - 1 do check(fx) end
  end
  local master = reaper.GetMasterTrack(0)
  if tracks == nil or tracks[master] then check_track(master, -1) end
  for t = 0, reaper.CountTracks(0) - 1 do
    local track = reaper.GetTrack(0, t)
    if (tracks == nil and reaches_master(track)) or (tracks ~= nil and tracks[track]) then check_track(track, t) end
  end
  for _, entry in ipairs(heard_items(tracks, range_start, range_end)) do
    local take = reaper.GetActiveTake(entry.item)
    for fx = 0, take and reaper.TakeFX_GetCount(take) - 1 or -1 do
      if reaper.TakeFX_GetOffline(take, fx) then
        warn(select(2, reaper.TakeFX_GetFXName(take, fx, "")),
          "item " .. entry.index .. " of track " .. track_index_of(entry.track) .. " '" .. get_track_name(entry.track) .. "'")
      end
    end
  end
  return warnings
end

-- Brings the offline media of the heard items back online, then warns about the items whose audio
-- source is still offline or whose file is gone. Returns the warnings and the files brought online.
local function check_sources(tracks, range_start, range_end)
  local heard = heard_items(tracks, range_start, range_end)
  local items = {}
  for _, entry in ipairs(heard) do items[#items + 1] = entry.item end
  local brought = bring_online(items)
  local problems = {}
  for _, entry in ipairs(heard) do
    local take = reaper.GetActiveTake(entry.item)
    local source = take and reaper.GetMediaItemTake_Source(take)
    local path = source and reaper.GetMediaSourceFileName(source, "") or ""
    if path ~= "" then
      local reason
      if not file_exists(path) then reason = "its file is missing"
      elseif (reaper.GetMediaSourceLength(source)) == 0 then reason = "its source is offline or empty" end
      if reason then
        problems[#problems + 1] = "item " .. entry.index .. " on track " .. track_index_of(entry.track) .. " '"
          .. get_track_name(entry.track) .. "' renders as silence: " .. reason .. " (" .. path .. ")"
      end
    end
  end
  return problems, brought
end

-- Stops the render when args.refuse_offline is set and `problems` is not empty.
local function refuse_when_offline(args, problems)
  if args.refuse_offline == true and #problems > 0 then
    error("render refused, a source is offline or missing: " .. table.concat(problems, "; "), 0)
  end
end

-- Writing the project file is the caller's decision (#235): a render never does it by itself, even
-- when the render settings or REAPER leave the tab changed. `save_after` asks for it, and needs a
-- project that has a file, or REAPER would ask for one in a dialog.
local function require_saved_project(args)
  if args.save_after == true and (project_path() or "") == "" then
    error("the project has never been saved; save it before using save_after", 0)
  end
end

-- Saves the project even when the tab is clean: the caller asked for the file to be written.
local function save_current_project()
  reaper.MarkProjectDirty(0)
  reaper.Main_SaveProject(0, false)
end

-- The tab's dirty state around a render. Returns a function that saves when args.save_after asks and
-- adds `project_dirty_before` and `project_dirty_after` to the result.
local function dirty_guard(args)
  require_saved_project(args)
  local before = reaper.IsProjectDirty(0) == 1
  return function(result)
    if args.save_after == true then save_current_project() end
    result.project_dirty_before = before
    result.project_dirty_after = reaper.IsProjectDirty(0) == 1
    return result
  end
end

-- Seconds of audio a render of the given range should produce (nil when it cannot be known).
local function expected_seconds(args)
  local tail = args.tail_seconds or 0
  if args.start_seconds ~= nil and args.end_seconds ~= nil then return args.end_seconds - args.start_seconds + tail end
  local length = reaper.GetProjectLength(0)
  local rate = reaper.Master_GetPlayRate and reaper.Master_GetPlayRate(0) or 1
  if length > 0 and rate > 0 then return length / rate + tail end
end

-- Render helpers ------------------------------------------------------------------------------
-- REAPER never overwrites a render: it writes NAME-001.wav and leaves the old file in place, so a
-- caller that reads NAME.wav reads stale audio. The render handlers delete the files they are
-- about to write (args.overwrite = false keeps them) and report what ended up on disk.
-- REAPER names the files itself: right extension for any format, wildcards filled in, and the
-- plain name even when such a file exists. Read it after the render settings are set.
local function render_targets()
  local paths = {}
  for path in (get_project_string("RENDER_TARGETS") .. ";"):gmatch("([^;]*);") do
    if path ~= "" then paths[#paths + 1] = path end
  end
  return paths
end

-- The rate of the written files, and a warning when the project has another one and the caller did
-- not ask. `render_srate` is the render setting after the render (REAPER fills it in when it picks a
-- rate itself), 0 = the project's rate. MP3 has no rate above 48000 Hz.
local function sample_rate_report(requested, render_srate, project_srate, targets)
  local rate = render_srate > 0 and render_srate or project_srate
  if rate <= 0 then return nil end
  if (targets[1] or ""):lower():match("%.mp3$") then rate = math.min(rate, 48000) end
  rate = math.floor(rate)
  if requested ~= nil or project_srate <= 0 or rate == math.floor(project_srate) then return rate end
  return rate, string.format("rendered at %d Hz while the project's sample rate is %d Hz (the saved render settings "
    .. "or REAPER choose it): give sample_rate to set it for this render", rate, math.floor(project_srate))
end

local function rendered_rate(args, targets)
  return sample_rate_report(args.sample_rate, reaper.GetSetProjectInfo(0, "RENDER_SRATE", 0, false),
    reaper.GetSetProjectInfo(0, "PROJECT_SRATE", 0, false), targets)
end

local NO_TARGETS = "REAPER did not name the files it writes: old files were not deleted and the written files are not listed"

local function clear_targets(paths)
  local removed, failed = {}, {}
  for _, path in ipairs(paths or {}) do
    if file_exists(path) then
      if os.remove(path) then removed[#removed + 1] = path else failed[#failed + 1] = path end
    end
  end
  return removed, failed
end

local function describe_files(paths)
  local files, warnings = {}, {}
  for _, path in ipairs(paths or {}) do
    local handle = io.open(path, "rb")
    if handle then
      local size = handle:seek("end")
      handle:close()
      files[#files + 1] = { path = path, bytes = size }
    else
      files[#files + 1] = { path = path, missing = true }
      local numbered = path:gsub("(%.%w+)$", "-001%1")
      if file_exists(numbered) then
        warnings[#warnings + 1] = path .. " was not written, but " .. numbered .. " exists: an older file blocked the render"
      else
        warnings[#warnings + 1] = path .. " was not written"
      end
    end
  end
  return files, warnings
end

-- Saves the project and opens it again, so the render sees the saved state (a project edited in
-- place has rendered silent or wrong).
local function refresh_project()
  local path = project_path()
  if path == nil or path == "" then error("the project has never been saved; save it before using fresh") end
  handlers.save_project({})
  handlers.open_project({ path = path, discard_unsaved = true })
end

-- Renders the whole project (master mix) with the project's saved render
-- format. Blocks REAPER's UI thread until the render finishes.
handlers.render_project = function(args)
  if type(args.directory) ~= "string" or args.directory == "" then error("directory must be a non-empty string") end
  if type(args.name) ~= "string" or args.name == "" then error("name must be a non-empty string") end
  check_output(args)
  if args.fresh then refresh_project() end
  local source_warnings, brought = check_sources(nil, args.start_seconds, args.end_seconds)
  refuse_when_offline(args, source_warnings)
  local finish = dirty_guard(args)
  local before = render_state()
  set_project_string("RENDER_FILE", args.directory)
  set_project_string("RENDER_PATTERN", args.name)
  reaper.GetSetProjectInfo(0, "RENDER_SETTINGS", 0, true)
  local restore_range = use_render_range(args)
  local restore_output = use_render_output(args)
  local targets = render_targets()
  local removed, failed = {}, {}
  if args.overwrite ~= false then removed, failed = clear_targets(targets) end
  local started = reaper.time_precise()
  -- File: Render project, using the most recent render settings, auto-close render dialog
  reaper.Main_OnCommand(42230, 0)
  local elapsed = reaper.time_precise() - started
  local rate, rate_warning = rendered_rate(args, targets)
  local settings = render_state()
  restore_range()
  restore_output()
  set_project_string("RENDER_FILE", before.file)
  set_project_string("RENDER_PATTERN", before.pattern)
  reaper.GetSetProjectInfo(0, "RENDER_SETTINGS", before.settings, true)
  local files, warnings = describe_files(targets)
  for _, path in ipairs(failed) do
    warnings[#warnings + 1] = "could not delete the old file (in use?): " .. path
  end
  if #targets == 0 then warnings[#warnings + 1] = NO_TARGETS end
  if rate_warning then warnings[#warnings + 1] = rate_warning end
  for _, text in ipairs(source_warnings) do warnings[#warnings + 1] = text end
  for _, text in ipairs(offline_fx_warnings(nil, args.start_seconds, args.end_seconds)) do warnings[#warnings + 1] = text end
  return finish({
    directory = args.directory,
    name = args.name,
    expected_seconds = expected_seconds(args),
    sample_rate = rate,
    elapsed_seconds = elapsed,
    files = files,
    removed_old_files = removed,
    brought_online = brought,
    warnings = warnings,
    previous_settings = before,
    settings = settings,
  })
end

-- Renders the given tracks as separate stem files (each track's own output,
-- including everything routed into it) named after the track. Blocks REAPER
-- until done and restores the previous render settings and selection.
handlers.render_stems = function(args)
  if type(args.directory) ~= "string" or args.directory == "" then error("directory must be a non-empty string") end
  if type(args.tracks) ~= "table" or #args.tracks == 0 then error("tracks must be a non-empty list of indexes") end
  check_output(args)
  if args.fresh then refresh_project() end
  local wanted = {}
  for _, index in ipairs(args.tracks) do wanted[#wanted + 1] = resolve_track(index, "tracks") end
  local source_warnings, brought = check_sources(feeding_tracks(wanted), args.start_seconds, args.end_seconds)
  refuse_when_offline(args, source_warnings)
  local finish = dirty_guard(args)
  local before = render_state()
  local before_selected = {}
  for i = 0, reaper.CountTracks(0) - 1 do
    local track = reaper.GetTrack(0, i)
    before_selected[i] = reaper.IsTrackSelected(track)
    reaper.SetTrackSelected(track, false)
  end
  local names = {}
  for _, index in ipairs(args.tracks) do
    local track = resolve_track(index, "tracks")
    reaper.SetTrackSelected(track, true)
    names[#names + 1] = get_track_name(track)
  end
  local pattern = args.pattern or "$track"
  set_project_string("RENDER_FILE", args.directory)
  set_project_string("RENDER_PATTERN", pattern)
  reaper.GetSetProjectInfo(0, "RENDER_SETTINGS", 3, true) -- stems: selected tracks
  local restore_range = use_render_range(args)
  local restore_output = use_render_output(args)
  local targets = render_targets()
  local removed, failed = {}, {}
  if args.overwrite ~= false then removed, failed = clear_targets(targets) end
  local started = reaper.time_precise()
  reaper.Main_OnCommand(42230, 0)
  local elapsed = reaper.time_precise() - started
  local rate, rate_warning = rendered_rate(args, targets)
  restore_range()
  restore_output()
  set_project_string("RENDER_FILE", before.file)
  set_project_string("RENDER_PATTERN", before.pattern)
  reaper.GetSetProjectInfo(0, "RENDER_SETTINGS", before.settings, true)
  reaper.GetSetProjectInfo(0, "RENDER_BOUNDSFLAG", before.bounds, true)
  for i = 0, reaper.CountTracks(0) - 1 do
    reaper.SetTrackSelected(reaper.GetTrack(0, i), before_selected[i] or false)
  end
  local files, warnings = describe_files(targets)
  for _, path in ipairs(failed) do
    warnings[#warnings + 1] = "could not delete the old file (in use?): " .. path
  end
  if #targets == 0 then warnings[#warnings + 1] = NO_TARGETS end
  if rate_warning then warnings[#warnings + 1] = rate_warning end
  for _, text in ipairs(source_warnings) do warnings[#warnings + 1] = text end
  for _, text in ipairs(offline_fx_warnings(feeding_tracks(wanted), args.start_seconds, args.end_seconds)) do warnings[#warnings + 1] = text end
  return finish({
    directory = args.directory,
    tracks = names,
    expected_seconds = expected_seconds(args),
    sample_rate = rate,
    elapsed_seconds = elapsed,
    files = files,
    removed_old_files = removed,
    brought_online = brought,
    warnings = warnings,
  })
end

-- Variants ------------------------------------------------------------------------------------
-- Renders the same tracks several times with different tracks muted or unmuted ("live only",
-- "trigger only", "everything"). Each variant is saved and the project reopened before the render
-- (fresh, unless fresh = false), and the original mute states are restored at the end. They are saved
-- only when a render was fresh (the file holds a variant's mutes then) or save_after asks.
-- variants: [{ name, mute = [names or indexes], unmute = [...] }]. In `pattern`, {variant} is
-- replaced by the variant name.
handlers.render_variants = function(args)
  if type(args.variants) ~= "table" or #args.variants == 0 then error("variants must be a non-empty list") end
  if type(args.tracks) ~= "table" or #args.tracks == 0 then error("tracks must be a non-empty list of indexes") end
  require_saved_project(args)
  check_output(args)
  local function find_track(ref)
    if type(ref) == "number" then return (resolve_track(ref, "track")) end
    for i = 0, reaper.CountTracks(0) - 1 do
      local track = reaper.GetTrack(0, i)
      if get_track_name(track) == ref then return track end
    end
    error("no track named " .. tostring(ref))
  end
  local original = {}
  for i = 0, reaper.CountTracks(0) - 1 do
    original[i] = reaper.GetMediaTrackInfo_Value(reaper.GetTrack(0, i), "B_MUTE")
  end
  local results = {}
  local ok, failure = pcall(function()
    for _, variant in ipairs(args.variants) do
      for i = 0, reaper.CountTracks(0) - 1 do
        reaper.SetMediaTrackInfo_Value(reaper.GetTrack(0, i), "B_MUTE", original[i])
      end
      for _, ref in ipairs(variant.mute or {}) do reaper.SetMediaTrackInfo_Value(find_track(ref), "B_MUTE", 1) end
      for _, ref in ipairs(variant.unmute or {}) do reaper.SetMediaTrackInfo_Value(find_track(ref), "B_MUTE", 0) end
      local pattern = (args.pattern or "$track-{variant}"):gsub("{variant}", variant.name or "variant")
      results[#results + 1] = {
        variant = variant.name,
        render = handlers.render_stems({
          directory = args.directory, tracks = args.tracks, pattern = pattern,
          start_seconds = args.start_seconds, end_seconds = args.end_seconds, format = args.format,
          bitrate_kbps = args.bitrate_kbps, sample_rate = args.sample_rate, mono = args.mono, tail_seconds = args.tail_seconds,
          overwrite = args.overwrite, fresh = args.fresh ~= false,
        }),
      }
    end
  end)
  for i = 0, reaper.CountTracks(0) - 1 do
    reaper.SetMediaTrackInfo_Value(reaper.GetTrack(0, i), "B_MUTE", original[i] or 0)
  end
  if args.fresh ~= false then handlers.save_project({})
  elseif args.save_after == true then save_current_project() end
  if not ok then error(failure, 0) end
  return { variants = results }
end

-- Region render matrix ------------------------------------------------------------------------
-- Which tracks render for each region when rendering through the matrix (region numbers as REAPER
-- shows them; track -1 is the master mix).
local function project_regions()
  local regions, i = {}, 0
  while true do
    local retval, is_region, position, region_end, name, number = reaper.EnumProjectMarkers3(0, i)
    if retval == 0 then break end
    if is_region then regions[#regions + 1] = { number = number, name = name, position = position, ["end"] = region_end } end
    i = i + 1
  end
  return regions
end

local function matrix_tracks(number)
  local tracks, i = {}, 0
  while true do
    local track = reaper.EnumRegionRenderMatrix(0, number, i)
    if not track then break end
    tracks[#tracks + 1] = { track = track_index_of(track), name = get_track_name(track) }
    i = i + 1
  end
  return tracks
end

handlers.get_region_render_matrix = function()
  local regions = project_regions()
  for _, region in ipairs(regions) do region.tracks = matrix_tracks(region.number) end
  return { regions = regions }
end

handlers.set_region_render_matrix = function(args)
  local number = require_int(args.region, "region", 0)
  local found
  for _, region in ipairs(project_regions()) do
    if region.number == number then found = region end
  end
  if not found then error("no region with number " .. number, 0) end
  if type(args.tracks) ~= "table" then error("tracks must be a list of track indexes (-1 = master)", 0) end
  local tracks = {}
  for _, index in ipairs(args.tracks) do tracks[#tracks + 1] = resolve_track(index, "tracks") end
  return S.undo("set region render matrix", function()
    if args.clear == true then
      for _, entry in ipairs(matrix_tracks(number)) do
        reaper.SetRegionRenderMatrix(0, number, resolve_track(entry.track), -1)
      end
    end
    for _, track in ipairs(tracks) do
      reaper.SetRegionRenderMatrix(0, number, track, args.remove == true and -1 or 1)
    end
    return handlers.get_region_render_matrix()
  end)
end

local function matrix_is_empty()
  for _, region in ipairs(project_regions()) do
    if reaper.EnumRegionRenderMatrix(0, region.number, 0) then return false end
  end
  return true
end

-- Renders every region to its own file, through the master mix or the region render matrix. The
-- files REAPER is about to write (RENDER_TARGETS) are deleted first unless overwrite is false.
handlers.render_regions = function(args)
  if type(args.directory) ~= "string" or args.directory == "" then error("directory must be a non-empty string", 0) end
  if #project_regions() == 0 then error("the project has no regions", 0) end
  check_output(args)
  local use_matrix = args.use_matrix == true
  if use_matrix and matrix_is_empty() then error("the region render matrix is empty", 0) end
  -- The matrix can render any track, muted or not, so with it every track is checked.
  local matrix_sources
  if use_matrix then
    matrix_sources = {}
    for i = 0, reaper.CountTracks(0) - 1 do matrix_sources[reaper.GetTrack(0, i)] = true end
  end
  local source_warnings, brought = check_sources(matrix_sources)
  local before = render_state()
  local before_bounds = reaper.GetSetProjectInfo(0, "RENDER_BOUNDSFLAG", 0, false)
  set_project_string("RENDER_FILE", args.directory)
  set_project_string("RENDER_PATTERN", args.pattern or (use_matrix and "$region-$track" or "$region"))
  reaper.GetSetProjectInfo(0, "RENDER_SETTINGS", use_matrix and 8 or 0, true)
  reaper.GetSetProjectInfo(0, "RENDER_BOUNDSFLAG", 3, true) -- all project regions
  local restore_output = use_render_output(args)
  local targets = render_targets()
  local removed, failed = {}, {}
  if args.overwrite ~= false then removed, failed = clear_targets(targets) end
  local started = reaper.time_precise()
  reaper.Main_OnCommand(42230, 0)
  local elapsed = reaper.time_precise() - started
  local rate, rate_warning = rendered_rate(args, targets)
  restore_output()
  set_project_string("RENDER_FILE", before.file)
  set_project_string("RENDER_PATTERN", before.pattern)
  reaper.GetSetProjectInfo(0, "RENDER_SETTINGS", before.settings, true)
  reaper.GetSetProjectInfo(0, "RENDER_BOUNDSFLAG", before_bounds, true)
  local files, warnings = describe_files(targets)
  for _, path in ipairs(failed) do warnings[#warnings + 1] = "could not delete the old file (in use?): " .. path end
  if rate_warning then warnings[#warnings + 1] = rate_warning end
  for _, text in ipairs(source_warnings) do warnings[#warnings + 1] = text end
  -- With the matrix any track can be rendered, each with or without the master chain.
  if matrix_sources then matrix_sources[reaper.GetMasterTrack(0)] = true end
  for _, text in ipairs(offline_fx_warnings(matrix_sources)) do warnings[#warnings + 1] = text end
  return { directory = args.directory, sample_rate = rate, elapsed_seconds = elapsed, files = files, removed_old_files = removed,
    brought_online = brought, warnings = warnings }
end
