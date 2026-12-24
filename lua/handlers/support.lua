-- Helpers shared by the handler modules. Loaded first by reaper_mcp_handlers.lua.

-- Command handlers for the reaper-mcp-rs bridge. Loaded by reaper_mcp_bridge.lua and
-- reloaded by the `reload` command, so edits apply without restarting REAPER.

local function get_track_name(track)
  local _, name = reaper.GetSetMediaTrackInfo_String(track, "P_NAME", "", false)
  return name
end

-- ---------------------------------------------------------------------------
-- Helpers shared by the richer handlers below.
-- ---------------------------------------------------------------------------

local function require_int(value, field, minimum)
  if type(value) ~= "number" or value % 1 ~= 0 or value < (minimum or 0) then
    error(field .. " must be an integer >= " .. tostring(minimum or 0))
  end
  return math.floor(value)
end

-- The master ignores B_SHOWINTCP and B_SHOWINMIXER. Its own flags: 1 = shown in the track list,
-- 2 = hidden in the mixer.
local MASTER_VISIBILITY = { B_SHOWINTCP = { bit = 1, shown = 1 }, B_SHOWINMIXER = { bit = 2, shown = 0 } }

local function track_shown(track, key)
  if track ~= reaper.GetMasterTrack(0) then return reaper.GetMediaTrackInfo_Value(track, key) ~= 0 end
  local flag = MASTER_VISIBILITY[key]
  return (reaper.GetMasterTrackVisibility() & flag.bit) // flag.bit == flag.shown
end

local function set_track_shown(track, key, shown)
  if track ~= reaper.GetMasterTrack(0) then
    reaper.SetMediaTrackInfo_Value(track, key, shown and 1 or 0)
    return
  end
  local flag = MASTER_VISIBILITY[key]
  local bit = (shown and flag.shown or 1 - flag.shown) * flag.bit
  reaper.SetMasterTrackVisibility((reaper.GetMasterTrackVisibility() & ~flag.bit) | bit)
end

-- Track index -1 addresses the master track.
local function resolve_track(index, field)
  field = field or "track"
  local i = require_int(index, field, -1)
  local track
  if i == -1 then track = reaper.GetMasterTrack(0) else track = reaper.GetTrack(0, i) end
  if not track then error(field .. " index is out of range") end
  return track, i
end

-- An FX chain: a track's (the TrackFX_* functions) or the active take's of an item (TakeFX_*).
-- The FX helpers and handlers take a chain, or a plain track for the track's chain.
local function as_chain(owner)
  if type(owner) == "table" and owner.prefix then return owner end
  return { owner = owner, prefix = "TrackFX_", track = owner }
end

-- fx_call(chain, "GetCount") calls TrackFX_GetCount(track) or TakeFX_GetCount(take).
-- The record-input chain is reached through the TrackFX_* functions at FX indexes from 0x1000000.
local INPUT_FX = 0x1000000

local function input_fx_call(track, name, ...)
  if name == "GetCount" then return reaper.TrackFX_GetRecCount(track) end
  if name == "AddByName" then
    local fx_name, _, instantiate = ...
    return reaper.TrackFX_AddByName(track, fx_name, true, instantiate)
  end
  if name == "CopyToTrack" then
    local fx, destination, index, move = ...
    return reaper.TrackFX_CopyToTrack(track, INPUT_FX + fx, destination, INPUT_FX + index, move)
  end
  -- Every other function takes the FX index first.
  return reaper["TrackFX_" .. name](track, INPUT_FX + (...), select(2, ...))
end

local function fx_call(chain, name, ...)
  chain = as_chain(chain)
  if chain.input then return input_fx_call(chain.owner, name, ...) end
  return reaper[chain.prefix .. name](chain.owner, ...)
end

-- The chain the arguments name: the track's, or with `item` the active take's of that item.
local function resolve_chain(args)
  local track, index = resolve_track(args.track)
  if args.input then
    if args.item ~= nil then error("give item and input one at a time: takes have no record-input FX", 0) end
    if index == -1 then
      error("the master track has no record-input chain (REAPER keeps its monitoring FX there, outside the project)", 0)
    end
    return { owner = track, prefix = "TrackFX_", track = track, input = true }, index
  end
  if args.item == nil then return as_chain(track), index end
  local item = reaper.GetTrackMediaItem(track, require_int(args.item, "item", 0))
  if not item then error("item index is out of range", 0) end
  local take = reaper.GetActiveTake(item)
  if not take then error("the item has no active take", 0) end
  return { owner = take, prefix = "TakeFX_", track = track, take = take, item = item }, index
end

-- An FX parameter's automation envelope on a track or a take.
local function fx_envelope(chain, fx, param, create)
  chain = as_chain(chain)
  if chain.input then error("record-input FX have no automation envelopes", 0) end
  if chain.take then return reaper.TakeFX_GetEnvelope(chain.take, fx, param, create) end
  return reaper.GetFXEnvelope(chain.owner, fx, param, create)
end

-- A top-level FX index, or an address inside a container (0x2000000 and up, from list_fx_tree).
local function resolve_fx(chain, fx, field)
  field = field or "fx"
  local i = require_int(fx, field, 0)
  chain = as_chain(chain) -- most callers pass the track, which is userdata in REAPER
  if i >= 0x2000000 and not chain.input then
    if not fx_call(chain, "GetFXName", i, "") then error(field .. " address is not an FX on this track") end
    return i
  end
  if i >= fx_call(chain, "GetCount") then error(field .. " index is out of range") end
  return i
end

local function db_to_gain(db) return 10 ^ (db / 20) end

local function gain_to_db(gain)
  if gain <= 0 then return -150 end
  return 20 * math.log(gain, 10)
end

local function track_index_of(track)
  if not track then return nil end
  local number = reaper.GetMediaTrackInfo_Value(track, "IP_TRACKNUMBER")
  if number == -1 then return -1 end
  return math.floor(number) - 1
end

-- A native custom color (I_CUSTOMCOLOR) as "#rrggbb", or nil when the custom-color flag is not set.
local function color_hex(native)
  native = math.floor(native or 0)
  if native & 0x1000000 == 0 then return nil end
  local r, g, b = reaper.ColorFromNative(native & 0xffffff)
  return string.format("#%02x%02x%02x", r, g, b)
end

-- Track color as "#rrggbb", or nil when the track has no custom color.
local function track_color(track) return color_hex(reaper.GetTrackColor(track)) end

-- Record monitoring (I_RECMON) and record mode (I_RECMODE) by name.
local MONITOR_NAMES = { [0] = "off", "on", "tape" }
local AUTOMATION_MODES = { [0] = "trim_read", "read", "touch", "write", "latch", "latch_preview" }
local RECORD_MODES = { [0] = "input", "output_stereo", "none", "output_stereo_latency_comp", "output_midi",
  "output_mono", "output_mono_latency_comp", "midi_overdub", "midi_replace" }

-- I_RECINPUT as a table: none, audio (1-based start channel, mono/stereo/multi) or MIDI
-- (device index, "all" or "vkb", channel 0 = all).
local function decode_record_input(value)
  value = math.floor(value)
  if value < 0 then return { kind = "none" } end
  if value & 4096 ~= 0 then
    local device = (value >> 5) & 63
    if device == 63 then device = "all" elseif device == 62 then device = "vkb" end
    return { kind = "midi", device = device, channel = value & 31 }
  end
  local channels = "mono"
  if value & 2048 ~= 0 then channels = "multi" elseif value & 1024 ~= 0 then channels = "stereo" end
  return { kind = "audio", channel = (value & 1023) + 1, channels = channels }
end

local function describe_track(track, index)
  local volume = reaper.GetMediaTrackInfo_Value(track, "D_VOL")
  return {
    index = index,
    name = get_track_name(track),
    guid = reaper.GetTrackGUID(track),
    volume = volume,
    volume_db = gain_to_db(volume),
    pan = reaper.GetMediaTrackInfo_Value(track, "D_PAN"),
    mute = reaper.GetMediaTrackInfo_Value(track, "B_MUTE") ~= 0,
    solo = reaper.GetMediaTrackInfo_Value(track, "I_SOLO"),
    phase_inverted = reaper.GetMediaTrackInfo_Value(track, "B_PHASE") ~= 0,
    folder_depth = reaper.GetMediaTrackInfo_Value(track, "I_FOLDERDEPTH"),
    parent_index = track_index_of(reaper.GetParentTrack(track)),
    channels = reaper.GetMediaTrackInfo_Value(track, "I_NCHAN"),
    master_send = reaper.GetMediaTrackInfo_Value(track, "B_MAINSEND") ~= 0,
    fx_enabled = reaper.GetMediaTrackInfo_Value(track, "I_FXEN") ~= 0,
    fx_count = reaper.TrackFX_GetCount(track),
    send_count = reaper.GetTrackNumSends(track, 0),
    receive_count = reaper.GetTrackNumSends(track, -1),
    item_count = reaper.CountTrackMediaItems(track),
    show_in_tcp = track_shown(track, "B_SHOWINTCP"),
    show_in_mixer = track_shown(track, "B_SHOWINMIXER"),
    height = reaper.GetMediaTrackInfo_Value(track, "I_HEIGHTOVERRIDE"),
    tcp_layout = select(2, reaper.GetSetMediaTrackInfo_String(track, "P_TCP_LAYOUT", "", false)),
    mcp_layout = select(2, reaper.GetSetMediaTrackInfo_String(track, "P_MCP_LAYOUT", "", false)),
    color = track_color(track),
    record_arm = reaper.GetMediaTrackInfo_Value(track, "I_RECARM") ~= 0,
    record_input = decode_record_input(reaper.GetMediaTrackInfo_Value(track, "I_RECINPUT")),
    monitor = MONITOR_NAMES[math.floor(reaper.GetMediaTrackInfo_Value(track, "I_RECMON"))],
    record_mode = RECORD_MODES[math.floor(reaper.GetMediaTrackInfo_Value(track, "I_RECMODE"))],
    automation_mode = AUTOMATION_MODES[math.floor(reaper.GetMediaTrackInfo_Value(track, "I_AUTOMODE"))],
  }
end

-- Paging of a long list, the contract of list_midi_notes: `offset` skips entries by index, `limit` caps
-- how many are returned (the server fills in its default), and next_offset is the index of the next
-- matching entry. `match(i)` filters, `row(i)` describes. Returns the rows and next_offset.
local function page(args, count, match, row)
  local limit = args.limit and require_int(args.limit, "limit", 1) or math.huge
  local offset = args.offset and require_int(args.offset, "offset", 0) or 0
  if args.compact ~= nil and type(args.compact) ~= "boolean" then error("compact must be true or false", 0) end
  local rows = {}
  for i = offset, count - 1 do
    if match(i) then
      if #rows >= limit then return rows, i end
      rows[#rows + 1] = row(i)
    end
  end
  return rows, nil
end

-- A case-insensitive "contains" filter on names; no filter matches everything.
local function name_filter(wanted)
  if wanted == nil then return function() return true end end
  if type(wanted) ~= "string" then error("name must be a string", 0) end
  wanted = wanted:lower()
  return function(name) return name:lower():find(wanted, 1, true) ~= nil end
end

local function fx_name(chain, fx)
  local _, name = fx_call(chain, "GetFXName", fx, "")
  return name
end

-- Matches an FX parameter by index, exact name, or case-insensitive substring.
local function find_param(chain, fx, param)
  if type(param) == "number" then
    local i = require_int(param, "param", 0)
    if i >= fx_call(chain, "GetNumParams", fx) then error("param index is out of range") end
    return i
  end
  if type(param) ~= "string" or param == "" then error("param must be an index or a name") end
  local wanted = param:lower()
  local partial
  for i = 0, fx_call(chain, "GetNumParams", fx) - 1 do
    local _, name = fx_call(chain, "GetParamName", fx, i, "")
    local lowered = name:lower()
    if lowered == wanted then return i end
    if not partial and lowered:find(wanted, 1, true) then partial = i end
  end
  if partial then return partial end
  error("no FX parameter matches '" .. param .. "'")
end

local function describe_send(track, category, i)
  local key = category < 0 and "P_SRCTRACK" or "P_DESTTRACK"
  local other = reaper.GetTrackSendInfo_Value(track, category, i, key)
  local volume = reaper.GetTrackSendInfo_Value(track, category, i, "D_VOL")
  return {
    send_index = i,
    other_track = track_index_of(other),
    other_name = other and get_track_name(other) or nil,
    volume = volume,
    volume_db = gain_to_db(volume),
    pan = reaper.GetTrackSendInfo_Value(track, category, i, "D_PAN"),
    mute = reaper.GetTrackSendInfo_Value(track, category, i, "B_MUTE") ~= 0,
    mode = reaper.GetTrackSendInfo_Value(track, category, i, "I_SENDMODE"),
    -- first source channel of the pair (0 = channels 1/2, 2 = 3/4 ...; -1 = none) and first destination channel
    source_channel = reaper.GetTrackSendInfo_Value(track, category, i, "I_SRCCHAN"),
    dest_channel = reaper.GetTrackSendInfo_Value(track, category, i, "I_DSTCHAN"),
    mono = reaper.GetTrackSendInfo_Value(track, category, i, "B_MONO") ~= 0,
    phase_inverted = reaper.GetTrackSendInfo_Value(track, category, i, "B_PHASE") ~= 0,
  }
end

local function undo(label, body)
  reaper.Undo_BeginBlock2(0)
  local ok, result = pcall(body)
  reaper.Undo_EndBlock2(0, "MCP: " .. label, -1)
  -- Plugin parameter changes made through the API do not always mark the project as changed,
  -- and REAPER then skips writing the file on save; mark it explicitly.
  reaper.MarkProjectDirty(0)
  reaper.TrackList_AdjustWindows(false)
  reaper.UpdateArrange()
  if not ok then error(result, 0) end
  return result
end

local function project_path()
  local _, path = reaper.EnumProjects(-1, "")
  return path
end

local function set_project_string(key, value) reaper.GetSetProjectInfo_String(0, key, value, true) end

local function get_project_string(key)
  local _, value = reaper.GetSetProjectInfo_String(0, key, "", false)
  return value
end

local function render_state()
  return {
    file = get_project_string("RENDER_FILE"),
    pattern = get_project_string("RENDER_PATTERN"),
    sample_rate = reaper.GetSetProjectInfo(0, "RENDER_SRATE", 0, false),
    channels = reaper.GetSetProjectInfo(0, "RENDER_CHANNELS", 0, false),
    bounds = reaper.GetSetProjectInfo(0, "RENDER_BOUNDSFLAG", 0, false),
    settings = reaper.GetSetProjectInfo(0, "RENDER_SETTINGS", 0, false),
  }
end

local function file_exists(path)
  local file = io.open(path, "rb")
  if file then file:close() return true end
  return false
end

-- Sets the given items' media offline or online through the actions, which work on the selection;
-- the selection is put back afterwards.
local function set_items_offline(items, offline)
  if #items == 0 then return end
  local selection = {}
  for i = 0, reaper.CountMediaItems(0) - 1 do
    local item = reaper.GetMediaItem(0, i)
    selection[#selection + 1] = { item, reaper.IsMediaItemSelected(item) }
    reaper.SetMediaItemSelected(item, false)
  end
  for _, item in ipairs(items) do reaper.SetMediaItemSelected(item, true) end
  -- 40440: Item: Set selected media offline, 40439: Item: Set selected media online
  reaper.Main_OnCommand(offline and 40440 or 40439, 0)
  for _, entry in ipairs(selection) do reaper.SetMediaItemSelected(entry[1], entry[2]) end
  reaper.UpdateArrange()
end

-- The file of the item's active take when it exists but REAPER has no audio from it (offline, for
-- example after a switch between project tabs).
local function offline_file(item)
  local take = reaper.GetActiveTake(item)
  local source = take and reaper.GetMediaItemTake_Source(take)
  local path = source and reaper.GetMediaSourceFileName(source, "") or ""
  if path ~= "" and file_exists(path) and (reaper.GetMediaSourceLength(source)) == 0 then return path end
end

-- Brings the offline media of `items` back online when the file is there. Returns the files that
-- have audio again, each once.
local function bring_online(items)
  local offline = {}
  for _, item in ipairs(items) do
    local path = offline_file(item)
    if path then offline[#offline + 1] = { item = item, path = path } end
  end
  local wanted = {}
  for _, entry in ipairs(offline) do wanted[#wanted + 1] = entry.item end
  set_items_offline(wanted, false)
  local brought, seen = {}, {}
  for _, entry in ipairs(offline) do
    if not seen[entry.path] and not offline_file(entry.item) then
      seen[entry.path] = true
      brought[#brought + 1] = entry.path
    end
  end
  return brought
end

local function safe_filename(value)
  return (value:gsub('[<>:"/\\|?*%c]', "_"):gsub("%s+$", ""))
end

-- Musical time: bar.beat position of a project time, "17.1.00" = bar 17, beat 1, 0 % of the beat.
local function bbt(time)
  local beats, measures = reaper.TimeMap2_timeToBeats(0, time)
  local beat = math.floor(beats)
  return string.format("%d.%d.%02d", measures + 1, beat + 1, math.floor((beats - beat) * 100 + 0.5))
end

-- Every marker and region: enumeration index, the number REAPER shows, name, position, region end
-- and color.
local function list_markers_raw()
  local markers = {}
  local i = 0
  while true do
    local retval, is_region, position, region_end, name, number, color = reaper.EnumProjectMarkers3(0, i)
    if retval == 0 then break end
    markers[#markers + 1] = {
      index = i, number = number, name = name, position = position,
      is_region = is_region, region_end = is_region and region_end or nil, color = color,
    }
    i = i + 1
  end
  return markers
end

-- The active MIDI take of an item given by track and item index.
local function midi_take(args)
  local track = resolve_track(args.track)
  local index = require_int(args.item, "item", 0)
  local item = reaper.GetTrackMediaItem(track, index)
  if not item then error("item index is out of range") end
  local take = reaper.GetActiveTake(item)
  if not take or not reaper.TakeIsMIDI(take) then error("the item has no MIDI take") end
  return take, item, track, index
end

return {
  list_markers_raw = list_markers_raw,
  AUTOMATION_MODES = AUTOMATION_MODES,
  as_chain = as_chain,
  bring_online = bring_online,
  fx_call = fx_call,
  fx_envelope = fx_envelope,
  resolve_chain = resolve_chain,
  MONITOR_NAMES = MONITOR_NAMES,
  midi_take = midi_take,
  RECORD_MODES = RECORD_MODES,
  bbt = bbt,
color_hex = color_hex,
  db_to_gain = db_to_gain,
  describe_send = describe_send,
  describe_track = describe_track,
  file_exists = file_exists,
  find_param = find_param,
  fx_name = fx_name,
  gain_to_db = gain_to_db,
  get_project_string = get_project_string,
  get_track_name = get_track_name,
  name_filter = name_filter,
  page = page,
  project_path = project_path,
  render_state = render_state,
  require_int = require_int,
  resolve_fx = resolve_fx,
  resolve_track = resolve_track,
  safe_filename = safe_filename,
  set_items_offline = set_items_offline,
  set_project_string = set_project_string,
  set_track_shown = set_track_shown,
  track_index_of = track_index_of,
  undo = undo,
}
