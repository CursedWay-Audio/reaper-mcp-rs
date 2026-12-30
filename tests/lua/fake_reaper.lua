-- A small in-memory stand-in for REAPER's ReaScript API: enough of the project model (tracks and
-- markers) to run the real bridge and handlers outside REAPER. Calling a function that is not
-- faked raises an error that names it, so a test that needs more fails loudly.
--
-- Usage: lua fake_reaper.lua <path to reaper_mcp_bridge.lua> <seconds to run>
-- The bridge reads REAPER_MCP_DIR; the loop ends when a file named `stop` appears there.

local bridge_path, max_seconds = arg[1], tonumber(arg[2] or "30")
local ipc_dir = assert(os.getenv("REAPER_MCP_DIR"), "REAPER_MCP_DIR must be set")

local fake_tracks = {}
local function new_project()
  return { tracks = {}, markers = {}, tempos = {}, dirty = false, next_guid = 1, info = {},
    undo = {}, redo = {}, play_state = 0, cursor = 0, ["repeat"] = false }
end
-- The open project tabs; `project` is the active one. Functions that take a project accept a tab
-- table, or 0 for the active one.
local project = new_project()
local projects = { project }
local function resolve_project(p) return type(p) == "table" and p.tracks and p or project end
local next_fake_guid = 0
-- REAPER's tracks, items, takes and envelopes are userdata: a handler that reads a field of one fails
-- with "attempt to index a userdata value". Each is a real (closed file) userdata here; only this
-- file may read and write the fields behind it.
local function userdata(data)
  local handle = io.open(arg[0], "rb")
  handle:close()
  local own = debug.getinfo(1, "S").source
  local function check(level)
    local caller = debug.getinfo(level or 3, "S")
    if caller and caller.source ~= own then error("attempt to index a userdata value", 3) end
  end
  return debug.setmetatable(handle, {
    __index = function(_, key) check() return data[key] end,
    __newindex = function(_, key, value) check() data[key] = value end,
    __pairs = function() check(4) return next, data, nil end, -- 3 is pairs itself
  })
end

local master = userdata { name = "MASTER", guid = "{MASTER}", info = { IP_TRACKNUMBER = -1, D_VOL = 1 },
  fx = {}, sends = {}, items = {}, envelopes = {}, note_names = {}, selected = false }

local function new_track()
  local guid = string.format("{00000000-0000-4000-8000-%012d}", project.next_guid)
  project.next_guid = project.next_guid + 1
  return userdata {
    name = "",
    guid = guid,
    info = { D_VOL = 1, D_PAN = 0, B_MUTE = 0, I_SOLO = 0, B_PHASE = 0, I_FOLDERDEPTH = 0,
      I_NCHAN = 2, B_MAINSEND = 1, I_FXEN = 1, I_RECARM = 0, I_RECINPUT = 0, I_RECMON = 1, I_RECMODE = 0,
      I_CUSTOMCOLOR = 0, I_AUTOMODE = 0 },
    groups = {}, groups_high = {},
    fx = {}, sends = {}, items = {}, envelopes = {}, note_names = {}, selected = false,
  }
end

-- An automation envelope; its state chunk is built from these fields (see GetEnvelopeStateChunk).
local function new_envelope(tag, name)
  local guid = string.format("{EEEEEEEE-0000-4000-8000-%012d}", project.next_guid)
  project.next_guid = project.next_guid + 1
  return userdata { tag = tag, name = name, guid = guid, points = {}, ai = {}, act = 1, vis = 1 }
end

local function envelope_chunk(env)
  local lines = { "<" .. env.tag, "EGUID " .. env.guid, "ACT " .. env.act .. " -1", "VIS " .. env.vis .. " 1 1" }
  for _, ai in ipairs(env.ai) do
    lines[#lines + 1] = string.format("POOLEDENVINST %d %.14g %.14g 0 1 0 %.14g %.14g %d", ai.pool, ai.position,
      ai.length, ai.baseline, ai.amplitude, ai.loop)
  end
  lines[#lines + 1] = ">"
  return table.concat(lines, "\n") .. "\n"
end

-- Every envelope of a track: its own and those of its FX parameters.
local function track_envelopes(track)
  local all = {}
  for _, env in pairs(track.envelopes) do all[#all + 1] = env end
  for _, fx in ipairs(track.fx) do
    for _, p in ipairs(fx.params or {}) do
      if p.env then all[#all + 1] = p.env end
    end
  end
  return all
end

-- REAPER's FX addresses: a top-level index, or inside containers 0x2000000 + i1 + (n1 + 1) * (i2 +
-- (n2 + 1) * (i3 + ...)), with 1-based positions i1, i2, ... from the top level down and n1, n2, ...
-- the FX counts of the chains they are in. The path is the list of 1-based positions. The deepest
-- position may be one past the end (a place to insert at).
local function fx_path(track, address)
  if address < 0x2000000 then return { address + 1 } end
  local rest, list, path = address - 0x2000000, track.fx, {}
  while rest > 0 do
    local size = #list + 1
    local i = rest % size
    rest = rest // size
    if i == 0 then i, rest = size, rest - 1 end
    path[#path + 1] = i
    local node = list[i]
    list = node and node.children or {}
  end
  return path
end

local function fx_address(track, path)
  if #path == 1 then return path[1] - 1 end
  local address, scale, list = 0, 1, track.fx
  for _, i in ipairs(path) do
    address = address + i * scale
    scale = scale * (#list + 1)
    list = list[i] and list[i].children or {}
  end
  return 0x2000000 + address
end

-- The chain holding the FX at a path, and its position there.
local function fx_parent(track, path)
  local list = track.fx
  for depth = 1, #path - 1 do list = list[path[depth]] and list[path[depth]].children or {} end
  return list, path[#path]
end

-- Record-input FX have addresses from 0x1000000 and a chain of their own (track.rec).
local INPUT_FX = 0x1000000
local function input_chain(track)
  track.rec = track.rec or {}
  return track.rec
end

local function fx_at(track, address)
  if address >= INPUT_FX and address < 2 * INPUT_FX then return input_chain(track)[address - INPUT_FX + 1] end
  local list, i = fx_parent(track, fx_path(track, address))
  return list[i]
end

local function index_of(track)
  for _, tab in ipairs(projects) do
    for i, candidate in ipairs(tab.tracks) do
      if candidate == track then return i, tab end
    end
  end
end

local function deep_copy(value)
  if type(value) ~= "table" and type(value) ~= "userdata" then return value end
  local out = {}
  for k, v in pairs(value) do out[k] = deep_copy(v) end
  if type(value) == "userdata" then return userdata(out) end
  return out
end

-- Fake plugins. Each parameter has a normalized value and a function that prints it like a plugin does.
FAKE_PLUGINS = {
  ReaComp = {
    { name = "Threshold", default = 1.0, format = function(v) return string.format("%.1f dB", -60 + v * 60) end },
    { name = "Ratio", default = 0.0, format = function(v) return string.format("%.1f:1", 1 + v * 19) end },
    { name = "Mode", default = 0.0, format = function(v) return v < 0.5 and "Stereo" or "Mono" end },
    presets = { { name = "Default", values = { 1.0, 0.0, 0.0 } }, { name = "Vocal", values = { 0.7, 0.2, 0.0 } } },
  },
  ReaEQ = {
    { name = "Gain", default = 0.5, format = function(v) return string.format("%.1f dB", -24 + v * 48) end },
  },
  -- ReaEQ with its parameters named "Freq-<band>", "Gain-<band>", "BW-<band>" as REAPER 7.86
  -- lists them; band type and enable state are named config parameters (see BANDTYPE below).
  ["ReaEQ (bands)"] = {
    { name = "Freq-Low Shelf", default = 0.25, format = function(v) return string.format("%.1f Hz", 20 + v * 400) end },
    { name = "Gain-Low Shelf", default = 0.5, format = function(v) return string.format("%.1f dB", -24 + v * 48) end },
    { name = "BW-Low Shelf", default = 0.2, format = function(v) return string.format("%.2f", v * 4) end },
    { name = "Freq-Band 2", default = 0.5, format = function(v) return string.format("%.1f Hz", 100 + v * 2000) end },
    { name = "Gain-Band 2", default = 0.75, format = function(v) return string.format("%.1f dB", -24 + v * 48) end },
    { name = "BW-Band 2", default = 0.5, format = function(v) return string.format("%.2f", v * 4) end },
    { name = "Global Gain", default = 0.5, format = function(v) return string.format("%.1f dB", -24 + v * 48) end },
    named = { BANDTYPE0 = "0", BANDTYPE1 = "8", BANDENABLED0 = "1", BANDENABLED1 = "1" },
  },
}

-- LoudMax as REAPER shows it (#280): no text for low values. Thresh formats other values; Output
-- (formats_only) formats nothing but 1.0, so its value can only be read once it is set.
FAKE_PLUGINS.LoudMax = {
  { name = "Thresh", default = 1.0, format = function(v) if v > 0.12 then return string.format("%.1f dB", -30 + v * 30) end end },
  { name = "Output", default = 1.0, formats_only = 1.0, format = function(v) return string.format("%.1f dB", -30 + v * 30) end },
}

-- A plugin with very many parameters, for the paging tests.
FAKE_PLUGINS.Big = {}
for i = 1, 4000 do
  FAKE_PLUGINS.Big[i] = { name = string.format("Macro control number %04d", i), default = 0.5,
    format = function(v) return string.format("%.1f %%", v * 100) end }
end

-- Global ExtState, by "section/key".
local fake_snapshots = {}
local fake_ext = {}

-- The main section's action list: a few built-in actions, one toggle, and a script with a named
-- command (REAPER returns named commands without the leading underscore).
local fake_actions = {
  { id = 1007, name = "Transport: Play" },
  { id = 1016, name = "Transport: Stop" },
  { id = 40001, name = "Track: Insert new track" },
  { id = 40209, name = "Élément : Appliquer les FX de piste/prise aux éléments" },
  { id = 40270, name = "Élément : Inverser les éléments en nouvelle prise" },
  { id = 41588, name = "Item: Glue items, expanding to time selection if any" },
  { id = 40362, name = "Item: Glue items, ignoring time selection" },
  { id = 40131, name = "Take: Crop to active take in items" },
  { id = 40224, name = "Take: Explode takes of items across tracks" },
  { id = 40642, name = "Take: Explode takes of items in place" },
  { id = 40643, name = "Take: Explode takes of items in order" },
  { id = 42635, name = "Take: Explode takes on selected tracks to fixed lanes" },
  { id = 40364, name = "Options: Toggle metronome", toggle = 0 },
  { id = 40076, name = "Record: Set record mode to time selection auto-punch" },
  { id = 40252, name = "Record: Set record mode to normal" },
  { id = 55001, name = "Script: my_script.lua", named = "RS1234abcd" },
}
local function fake_action(id)
  for _, action in ipairs(fake_actions) do if action.id == id then return action end end
end

local function fake_bpm() return project.tempos[1] and project.tempos[1].bpm or 120 end

-- The files the current render settings write: one per region with "all project regions" bounds,
-- else one; REAPER's $region wildcard is the region name.
function fake_render_targets()
  local strings = project.strings or {}
  local dir, pattern = strings.RENDER_FILE or "", strings.RENDER_PATTERN or "render"
  local format = strings.RENDER_FORMAT or ""
  -- "calf" is FLAC; "l3pm" (base64 "bDNw") is MP3.
  local ext = (format == "calf" and ".flac") or ((format == "l3pm" or format:find("^bDNw")) and ".mp3") or ".wav"
  local targets = {}
  if (project.info.RENDER_BOUNDSFLAG or 0) == 3 then
    for _, m in ipairs(project.markers) do
      if m.is_region then targets[#targets + 1] = dir .. "/" .. pattern:gsub("%$region", m.name) .. ext end
    end
  elseif project.info.RENDER_SETTINGS == 3 then
    for _, track in ipairs(project.tracks) do
      if track.selected then
        targets[#targets + 1] = dir .. "/" .. pattern:gsub("%$track", track.name or ""):gsub("%$year", "2000") .. ext
      end
    end
  else
    targets[1] = dir .. "/" .. pattern .. ext
  end
  return targets
end

local deferred
local fake
fake = {
  -- Script environment.
  GetResourcePath = function() return ipc_dir end,
  RecursiveCreateDirectory = function(path)
    if package.config:sub(1, 1) == "\\" then
      os.execute('mkdir "' .. path:gsub("/", "\\") .. '" >NUL 2>&1')
    else
      os.execute('mkdir -p "' .. path .. '" 2>/dev/null')
    end
    return 1
  end,
  -- The bridge registers itself as an action and asks for its process id (Windows only).
  AddRemoveReaScript = function() return 0 end,
  ExecProcess = function() return "" end,
  time_precise = function() return os.time() end,
  defer = function(fn) deferred = fn end,
  GetAppVersion = function() return "7.0/fake" end,

  -- Undo keeps the step names (the project itself is not rolled back); refresh has no effect here.
  Undo_BeginBlock2 = function() end,
  Undo_EndBlock2 = function(_, label)
    table.insert(project.undo, label)
    project.redo = {}
  end,
  Undo_CanUndo2 = function() return project.undo[#project.undo] end,
  Undo_CanRedo2 = function() return project.redo[#project.redo] end,
  Undo_DoUndo2 = function()
    local label = table.remove(project.undo)
    if label then table.insert(project.redo, label) end
    return label and 1 or 0
  end,
  Undo_DoRedo2 = function()
    local label = table.remove(project.redo)
    if label then table.insert(project.undo, label) end
    return label and 1 or 0
  end,

  -- Transport: play state bits as REAPER reports them (1 playing, 2 paused, 4 recording).
  GetPlayState = function() return project.play_state end,
  GetPlayPosition = function() return project.cursor end,
  OnPlayButton = function() project.play_state = 1 end,
  OnStopButton = function() project.play_state = 0 end,
  OnPauseButton = function() project.play_state = 2 end,
  CSurf_OnRecord = function() project.play_state = 5 end,
  GetSetRepeat = function(value)
    if value >= 0 then project["repeat"] = value == 1 end
    return project["repeat"] and 1 or 0
  end,
  -- Meters: while playing, channel 1 peaks at half the fader gain and channel 2 at a quarter; the
  -- hold keeps the loudest reading in dB (REAPER returns it as dB * 0.01, rounded to 0.01 dB).
  Track_GetPeakInfo = function(track, channel)
    if project.play_state & 1 == 0 then return 0 end
    local gain = track.info.D_VOL or 1
    local peak = (channel == 0 and 0.5 or 0.25) * gain
    track.hold = track.hold or {}
    local db = math.floor(20 * math.log(peak, 10) * 100 + 0.5) / 100
    if track.hold[channel] == nil or db > track.hold[channel] then track.hold[channel] = db end
    return peak
  end,
  Track_GetPeakHoldDB = function(track, channel, clear)
    local held = (track.hold or {})[channel] or -150
    if clear then track.hold[channel] = nil end
    return held * 0.01
  end,
  GetCursorPosition = function() return project.cursor end,
  SetEditCurPos = function(time) project.cursor = time end,
  -- Loop points linked to the time selection, REAPER's default: setting one sets both.
  GetSet_LoopTimeRange = function(set, is_loop, start, stop)
    local key = is_loop and "loop" or "selection"
    if set then
      project.loop = { start, stop }
      project.selection = { start, stop }
    end
    local current = project[key] or { 0, 0 }
    return current[1], current[2]
  end,
  MarkProjectDirty = function(p) resolve_project(p).dirty = true end,
  genGuid = function()
    next_fake_guid = next_fake_guid + 1
    return string.format("{ABCDABCD-0000-4000-8000-%012d}", next_fake_guid)
  end,
  SelectProjectInstance = function(p) project = p end,
  InsertTrackInProject = function(p, index) table.insert(resolve_project(p).tracks, index + 1, new_track()) end,
  IsProjectDirty = function() return project.dirty and 1 or 0 end,
  PreventUIRefresh = function() end,
  TrackList_AdjustWindows = function() end,
  UpdateArrange = function() end,
  UpdateTimeline = function() end,

  -- Tracks.
  CountTracks = function(p) return #resolve_project(p).tracks end,
  GetTrack = function(p, index) return resolve_project(p).tracks[index + 1] end,
  GetMasterTrack = function() return master end,
  -- &1: the master is shown in the track list; &2: it is hidden in the mixer. B_SHOWINTCP and
  -- B_SHOWINMIXER do nothing for it. A new project shows it in the mixer only.
  GetMasterTrackVisibility = function() return master.visibility or 0 end,
  SetMasterTrackVisibility = function(flag)
    local previous = master.visibility or 0
    master.visibility = flag
    return previous
  end,
  InsertTrackAtIndex = function(index) table.insert(project.tracks, index + 1, new_track()) end,
  DeleteTrack = function(track)
    local at, tab = index_of(track)
    table.remove(tab.tracks, assert(at, "unknown track"))
    for _, other in ipairs(tab.tracks) do
      for i = #other.sends, 1, -1 do
        if other.sends[i].dest == track then table.remove(other.sends, i) end
      end
    end
  end,
  GetTrackGUID = function(track) return track.guid end,
  -- The nearest folder still open before the track, from the I_FOLDERDEPTH values.
  GetParentTrack = function(track)
    local open = {}
    for _, other in ipairs(project.tracks) do
      if other == track then return open[#open] end
      local depth = other.info.I_FOLDERDEPTH or 0
      if depth > 0 then open[#open + 1] = other end
      for _ = 1, -depth do open[#open] = nil end
    end
  end,
  GetSetMediaTrackInfo_String = function(track, key, value, set)
    local lane = key:match("^P_LANENAME:(%d+)$")
    if lane then return true, tostring(tonumber(lane) + 1) end
    if key == "P_TCP_LAYOUT" or key == "P_MCP_LAYOUT" then
      if set then track.info[key] = value end
      return true, track.info[key] or ""
    end
    assert(key == "P_NAME", "fake reaper: only P_NAME and the layouts are supported, got " .. key)
    if set then track.name = value end
    return true, track.name
  end,
  GetMediaTrackInfo_Value = function(track, key)
    if key == "IP_TRACKNUMBER" and track ~= master then return index_of(track) end
    -- A new track is visible in the track list and the mixer.
    if (key == "B_SHOWINTCP" or key == "B_SHOWINMIXER") and track.info[key] == nil then return 1 end
    return track.info[key] or 0
  end,
  SetMediaTrackInfo_Value = function(track, key, value)
    -- "C_LANEPLAYS:n" = 1 plays that fixed lane alone.
    if key:match("^C_LANEPLAYS:") and value == 1 then
      for other in pairs(track.info) do
        if other:match("^C_LANEPLAYS:") then track.info[other] = 0 end
      end
    end
    track.info[key] = value
    return true
  end,

  -- Track chunks, selection and actions.
  GetTrackStateChunk = function(track)
    if track.chunk and not next(track_envelopes(track)) then return true, track.chunk end
    -- The FAKETRACK line names a snapshot that SetTrackStateChunk restores on another track. Items
    -- and receives are written the way REAPER writes them, so a copier has to take them out.
    fake_tracks[#fake_tracks + 1] = track
    local parts = { "<TRACK " .. track.guid .. "\n  NAME \"" .. track.name .. "\"\n  TRACKID " .. track.guid
      .. "\n  FAKETRACK " .. #fake_tracks .. "\n" }
    if next(track.groups) then parts[#parts + 1] = "  GROUP_FLAGS 1\n" end
    if next(track.groups_high) then parts[#parts + 1] = "  GROUP_FLAGS_HIGH 1\n" end
    local _, tab = index_of(track)
    for index, other in ipairs(tab and tab.tracks or {}) do
      for _, send in ipairs(other.sends) do
        -- REAPER writes a receive as a line or, in newer files, as a chunk, with its envelopes inside.
        if send.dest == track then
          parts[#parts + 1] = "  AUXRECV " .. (index - 1) .. " 0\n"
          parts[#parts + 1] = "  <AUXRECV " .. (index - 1) .. " 0\n"
          if track.name:find("Frozen") then parts[#parts + 1] = "    <AUXVOLENV\n    >\n" end
          parts[#parts + 1] = "  >\n"
        end
      end
    end
    if track.name:find("Frozen") then parts[#parts + 1] = "  <FREEZE 0 0\n  >\n" end
    for _, item in ipairs(track.items) do
      local _, chunk = fake.GetItemStateChunk(item)
      parts[#parts + 1] = chunk
    end
    for _, env in ipairs(track_envelopes(track)) do parts[#parts + 1] = envelope_chunk(env) end
    parts[#parts + 1] = ">\n"
    return true, table.concat(parts)
  end,
  -- Like REAPER, an envelope whose block is missing from the new chunk is gone.
  SetTrackStateChunk = function(track, chunk)
    local source = fake_tracks[tonumber(chunk:match("FAKETRACK (%d+)"))]
    -- A copy must not carry a freeze or a receive: refuse the chunk, so that a test notices.
    if source and source ~= track and (chunk:find("<FREEZE") or chunk:find("<AUX")) then return false end
    if source and source ~= track then
      for _, key in ipairs({ "name", "info", "fx", "envelopes", "note_names" }) do track[key] = deep_copy(source[key]) end
      -- Group membership travels only with its chunk line.
      if chunk:match("\n%s*GROUP_FLAGS ") then track.groups = deep_copy(source.groups) end
      if chunk:match("\n%s*GROUP_FLAGS_HIGH ") then track.groups_high = deep_copy(source.groups_high) end
      for _, env in ipairs(track_envelopes(track)) do
        env.ai = {}
      end
      for id in chunk:gmatch("FAKEITEM (%d+)") do
        fake.SetItemStateChunk(fake.AddMediaItemToTrack(track), "FAKEITEM " .. id)
      end
      -- As in REAPER, a receive names its source by track index in this project.
      local _, tab = index_of(track)
      for index in chunk:gmatch("AUXRECV (%d+)") do
        local from = tab.tracks[tonumber(index) + 1]
        if from then fake.CreateTrackSend(from, track) end
      end
      track.chunk = nil
      return true
    end
    local name = chunk:match('\n%s*NAME%s+"([^"]*)"')
    if name then track.name = name end
    track.note_names = {}
    local block = chunk:match("<MIDINOTENAMES[^\n]*\n(.-)\n[ \t]*>")
    if block then
      for line in block:gmatch("[^\n]+") do
        local chan, pitch, note_name = line:match('^%s*(-?%d+)%s+(%d+)%s+"([^"]*)"')
        if chan then
          track.note_names[tonumber(chan) .. ":" .. tonumber(pitch)] = note_name
        end
      end
    end
    for key, env in pairs(track.envelopes) do
      if not chunk:find(env.guid, 1, true) then track.envelopes[key] = nil end
    end
    for _, fx in ipairs(track.fx) do
      for _, p in ipairs(fx.params or {}) do
        if p.env and not chunk:find(p.env.guid, 1, true) then p.env = nil end
      end
    end
    track.chunk = chunk
    return true
  end,
  SetTrackSelected = function(track, selected) track.selected = selected end,
  IsTrackSelected = function(track) return track.selected == true end,
  IsMediaItemSelected = function(item) return item.selected == true end,
  GetGlobalAutomationOverride = function() return project.global_override or -1 end,
  SetGlobalAutomationOverride = function(mode) project.global_override = mode end,
  GetSetTrackGroupMembership = function(track, name, mask, value)
    local old = track.groups[name] or 0
    track.groups[name] = (old & ~mask) | (value & mask)
    return old
  end,
  GetSetTrackGroupMembershipHigh = function(track, name, mask, value)
    local old = track.groups_high[name] or 0
    track.groups_high[name] = (old & ~mask) | (value & mask)
    return old
  end,
  ReorderSelectedTracks = function(before)
    local selected, head, tail = {}, {}, {}
    for i, track in ipairs(project.tracks) do
      if track.selected then selected[#selected + 1] = track
      elseif i - 1 < before then head[#head + 1] = track
      else tail[#tail + 1] = track end
    end
    local order = {}
    for _, group in ipairs({ head, selected, tail }) do
      for _, track in ipairs(group) do order[#order + 1] = track end
    end
    project.tracks = order
    return true
  end,
  Main_OnCommand = function(command)
    local action = fake_action(command)
    if action and action.toggle then action.toggle = 1 - action.toggle end
    if command == 40859 then
      project = new_project()
      projects[#projects + 1] = project
    end
    if command == 40270 then
      for _, track in ipairs(project.tracks) do
        for _, item in ipairs(track.items) do
          if item.selected then
            local source = item.active.source
            local reversed = { path = source.path .. ".reversed" }
            local take = userdata { item = item, source = reversed, name = source.path:match("[^/]*$") .. " reversed", info = {}, markers = {} }
            table.insert(item.takes, take)
            item.active = take
          end
        end
      end
    elseif command == 40209 then
      for _, track in ipairs(project.tracks) do
        for _, item in ipairs(track.items) do
          if item.selected then
            local source = item.active.source
            local take = userdata { item = item, source = { path = source.path .. ".fx" }, name = source.path:match("[^/]*$") .. " fx", info = {}, markers = {} }
            table.insert(item.takes, take)
            item.active = take
          end
        end
      end
    elseif command == 40362 then
      -- Only this action glues the selected items as they are; 41588 expands to the time selection
      -- and is deliberately not faked. A fault hook: when this file exists the action does nothing, like a REAPER action that fails.
      local fault = io.open(ipc_dir .. "/fail_glue", "rb")
      if fault then fault:close() return end
      -- Another fault: the action runs but leaves nothing selected and creates no item.
      local empty = io.open(ipc_dir .. "/empty_glue", "rb")
      if empty then
        empty:close()
        for _, track in ipairs(project.tracks) do
          for _, item in ipairs(track.items) do item.selected = false end
        end
        return
      end
      for _, track in ipairs(project.tracks) do
        local first, last, selected = math.huge, -math.huge, {}
        for _, item in ipairs(track.items) do
          if item.selected then
            selected[#selected + 1] = item
            first = math.min(first, item.info.D_POSITION)
            last = math.max(last, item.info.D_POSITION + item.info.D_LENGTH)
          end
        end
        if #selected > 0 then
          local source = selected[1].active.source
          for _, item in ipairs(selected) do fake.DeleteTrackMediaItem(track, item) end
          local glued = fake.AddMediaItemToTrack(track)
          glued.info.D_POSITION, glued.info.D_LENGTH = first, last - first
          local take = fake.AddTakeToMediaItem(glued)
          take.source = { path = source.path .. ".glued" }
          take.name = "glued"
          glued.selected = true
        end
      end
    elseif command == 40131 then
      for _, track in ipairs(project.tracks) do
        for _, item in ipairs(track.items) do
          if item.selected then item.takes = { item.active } end
        end
      end
    elseif command == 40224 or command == 40642 or command == 40643 or command == 42635 then
      -- Every take of a selected item becomes an item of its own, which replaces the original:
      -- in place and fixed lanes stack them, in order puts them one after another, across tracks
      -- gives every take after the first a new track below the last one.
      for _, track in ipairs(project.tracks) do
        local exploded = {}
        for _, item in ipairs(track.items) do
          if #item.takes > 1 and (command == 42635 and track.selected or command ~= 42635 and item.selected) then
            exploded[#exploded + 1] = item
          end
        end
        for _, item in ipairs(exploded) do
          local length = item.info.D_LENGTH
          fake.DeleteTrackMediaItem(track, item)
          for i, take in ipairs(item.takes) do
            local target = track
            if command == 40224 and i > 1 then
              fake.InsertTrackAtIndex(#project.tracks)
              target = project.tracks[#project.tracks]
            end
            local piece = fake.AddMediaItemToTrack(target)
            for key, value in pairs(item.info) do piece.info[key] = value end
            if command == 40643 then piece.info.D_POSITION = item.info.D_POSITION + (i - 1) * length end
            take.item = piece
            if command == 42635 then
              piece.info.I_FIXEDLANE = i - 1
              track.info.I_FREEMODE, track.info.I_NUMFIXEDLANES = 2, #item.takes
              track.info["C_LANEPLAYS:0"] = 1
            end
            piece.takes, piece.active = { take }, take
          end
        end
      end
    elseif command == 42230 then
      -- Render with the most recent settings; like REAPER, an existing file gets a -001 sibling.
      -- Without a render rate and without a project rate in force REAPER sets one (7.86: 44100).
      if (project.info.RENDER_SRATE or 0) == 0 and (project.info.PROJECT_SRATE_USE or 0) == 0 then
        project.info.RENDER_SRATE = 44100
      end
      local srate = project.info.RENDER_SRATE or 0
      if srate == 0 then srate = project.info.PROJECT_SRATE end
      for _, path in ipairs(fake_render_targets()) do
        local existing = io.open(path, "rb")
        if existing then
          existing:close()
          path = path:gsub("(%.%w+)$", "-001%1")
        end
        local file = io.open(path, "wb")
        -- The file records the settings it was rendered with, so a test can read them.
        if file then
          local info = project.info
          file:write("RIFF fake render format=", (project.strings or {}).RENDER_FORMAT or "",
            " channels=", tostring(info.RENDER_CHANNELS or 0), " tailflag=", tostring(info.RENDER_TAILFLAG or 0),
            " tailms=", tostring(info.RENDER_TAILMS or 0),
            " srate=", tostring(srate), "\n")
          file:close()
        end
      end
    elseif command == 40440 or command == 40439 then
      -- Item: set selected media offline / online.
      for _, track in ipairs(project.tracks) do
        for _, item in ipairs(track.items) do
          local take = item.selected and (item.active or item.takes[1])
          -- A source whose file name starts with "stuck" does not come back online.
          if take and take.source and not (command == 40439 and take.source.path:match("stuck[^/]*$")) then
            take.source.offline = command == 40440
          end
        end
      end
    elseif command == 40297 then
      for _, track in ipairs(project.tracks) do track.selected = false end
    elseif command == 40406 or command == 40407 then
      local name = command == 40406 and "Volume" or "Pan"
      for _, track in ipairs(project.tracks) do
        if track.selected and not track.envelopes[name] then
          track.envelopes[name] = new_envelope(name == "Volume" and "VOLENV2" or "PANENV2", name)
          -- REAPER moves the fader (or pan) into the new envelope and resets the control (#236).
          if name == "Volume" then track.info.D_VOL = 1 else track.info.D_PAN = 0 end
        end
      end
    else
      -- Take envelope toggles on the selected items.
      local take_envelopes = { [40693] = "Volume", [40694] = "Pan", [40695] = "Mute", [41612] = "Pitch" }
      local name = take_envelopes[command]
      if not name then return end
      for _, track in ipairs(project.tracks) do
        for _, item in ipairs(track.items) do
          local take = item.active or item.takes[1]
          if item.selected and take then
            take.envelopes = take.envelopes or {}
            local found
            for _, env in ipairs(take.envelopes) do if env.name == name then found = env end end
            if not found then table.insert(take.envelopes, new_envelope(name:upper() .. "ENV", name)) end
          end
        end
      end
    end
  end,
  SelectAllMediaItems = function(_, selected)
    for _, track in ipairs(project.tracks) do
      for _, item in ipairs(track.items) do item.selected = selected end
    end
  end,
  SetMediaItemSelected = function(item, selected) item.selected = selected end,
  CountTakeEnvelopes = function(take) return #(take.envelopes or {}) end,
  GetTakeEnvelope = function(take, index) return (take.envelopes or {})[index + 1] end,
  GetTakeEnvelopeByName = function(take, name)
    for _, env in ipairs(take.envelopes or {}) do if env.name == name then return env end end
    return nil
  end,
  GetEnvelopeName = function(env) return true, env.name end,

  -- Automation items, kept in position order.
  CountAutomationItems = function(env) return #env.ai end,
  InsertAutomationItem = function(env, pool, position, length)
    if pool < 0 then
      project.next_pool = (project.next_pool or 0) + 1
      pool = project.next_pool
    end
    local entry = { pool = pool, position = position, length = length, start_offset = 0, play_rate = 1,
      baseline = 0.5, amplitude = 1, loop = 0 }
    local at = #env.ai + 1
    for i, ai in ipairs(env.ai) do if ai.position > position then at = i break end end
    table.insert(env.ai, at, entry)
    return at - 1
  end,
  GetSetAutomationItemInfo = function(env, index, field, value, set)
    local keys = { D_POOL_ID = "pool", D_POSITION = "position", D_LENGTH = "length", D_STARTOFFS = "start_offset",
      D_PLAYRATE = "play_rate", D_BASELINE = "baseline", D_AMPLITUDE = "amplitude", D_LOOPSRC = "loop" }
    local ai, key = env.ai[index + 1], keys[field]
    if not ai or not key then return 0 end
    if set then ai[key] = value end
    return ai[key]
  end,

  -- Sends and receives. category 0 = sends of the track, -1 = receives, 1 = hardware outputs.
  CreateTrackSend = function(source, destination)
    local send = { dest = destination, info = { D_VOL = 1, D_PAN = 0, B_MUTE = 0,
      I_SENDMODE = 0, I_SRCCHAN = 0, I_DSTCHAN = 0, B_MONO = 0, B_PHASE = 0 } }
    if destination == nil then
      source.hw = source.hw or {}
      table.insert(source.hw, send)
      return #source.hw - 1
    end
    table.insert(source.sends, send)
    return #source.sends - 1
  end,
  GetTrackNumSends = function(track, category)
    if category == 0 then return #track.sends end
    if category == 1 then return #(track.hw or {}) end
    local count = 0
    for _, other in ipairs(project.tracks) do
      for _, send in ipairs(other.sends) do if send.dest == track then count = count + 1 end end
    end
    return count
  end,
  GetTrackSendInfo_Value = function(track, category, index, key)
    local owner, send = track, track.sends[index + 1]
    if category == 1 then send = (track.hw or {})[index + 1] end
    if category < 0 then
      local seen = 0
      for _, other in ipairs(project.tracks) do
        for _, candidate in ipairs(other.sends) do
          if candidate.dest == track then
            if seen == index then owner, send = other, candidate end
            seen = seen + 1
          end
        end
      end
    end
    if key == "P_DESTTRACK" then return send.dest end
    if key == "P_SRCTRACK" then return owner end
    return send.info[key] or 0
  end,
  SetTrackSendInfo_Value = function(track, category, index, key, value)
    local list = category == 1 and track.hw or track.sends
    list[index + 1].info[key] = value
    return true
  end,
  RemoveTrackSend = function(track, category, index)
    local list = category == 1 and (track.hw or {}) or track.sends
    return table.remove(list, index + 1) ~= nil
  end,
  GetNumAudioOutputs = function() return 4 end,
  GetOutputChannelName = function(index) return "Out " .. (index + 1) end,

  -- FX chains: a few fake plugins with parameters that print like real ones.
  TrackFX_AddByName = function(track, name, input_fx)
    local chain = input_fx == true and input_chain(track) or track.fx
    if name == "Container" then
      table.insert(track.fx, { name = "Container", enabled = true, params = {}, children = {}, named = {} })
      return #track.fx - 1
    end
    local plugin = FAKE_PLUGINS[name]
    if not plugin then return -1 end
    local params = {}
    for _, spec in ipairs(plugin) do params[#params + 1] = { spec = spec, value = spec.default or 0 } end
    table.insert(chain, { name = name, enabled = true, params = params, named = {}, presets = plugin.presets or {},
      preset = -1 })
    return #chain - 1
  end,
  EnumInstalledFX = function(index)
    local list = { "VSTi: ReaSynth (Cockos)", "VSTi: ReaSynDr (Cockos)", "VST: ReaComp (Cockos)", "JS: Volume Adjustment" }
    local name = list[index + 1]
    if not name then return false end
    return true, name, name:gsub("^.-: ", "")
  end,
  TrackFX_GetCount = function(track) return #track.fx end,
  TrackFX_GetFXName = function(track, fx)
    local f = fx_at(track, fx)
    if not f then return false, "" end
    return true, (f.named and f.named.renamed_name ~= "" and f.named.renamed_name) or f.name
  end,
  TrackFX_GetEnabled = function(track, fx) return fx_at(track, fx).enabled end,
  TrackFX_SetEnabled = function(track, fx, enabled) fx_at(track, fx).enabled = enabled end,
  TrackFX_GetOffline = function(track, fx) return fx_at(track, fx).offline == true end,
  TrackFX_SetOffline = function(track, fx, offline) fx_at(track, fx).offline = offline end,
  TrackFX_GetRecCount = function(track) return #input_chain(track) end,
  TrackFX_Delete = function(track, fx)
    if fx >= INPUT_FX then return table.remove(input_chain(track), fx - INPUT_FX + 1) ~= nil end
    return table.remove(track.fx, fx + 1) ~= nil
  end,
  -- Moves an FX to an address, both read before the move: a top-level index, or a place inside a
  -- container.
  TrackFX_CopyToTrack = function(source, fx, destination, index)
    if fx >= INPUT_FX and fx < 2 * INPUT_FX then
      local list = input_chain(source)
      local from, to = fx - INPUT_FX + 1, index - INPUT_FX + 1
      local moved = table.remove(list, from)
      if from < to then to = to - 1 end
      table.insert(list, math.min(to, #list + 1), moved)
      return
    end
    local to_list, to = fx_parent(destination, fx_path(destination, index))
    local from_list, from = fx_parent(source, fx_path(source, fx))
    local moved = table.remove(from_list, from)
    if from_list == to_list and from < to then to = to - 1 end
    table.insert(to_list, math.min(to, #to_list + 1), moved)
  end,
  -- Presets: the plugin's own list; applying one sets its parameter values.
  TrackFX_GetPresetIndex = function(track, fx)
    local f = fx_at(track, fx)
    return f.preset or -1, #(f.presets or {})
  end,
  TrackFX_GetPreset = function(track, fx)
    local f = fx_at(track, fx)
    local preset = (f.presets or {})[(f.preset or -1) + 1]
    if not preset then return false, "" end
    for i, value in ipairs(preset.values) do
      if math.abs(f.params[i].value - value) > 1e-9 then return false, preset.name end
    end
    return true, preset.name
  end,
  TrackFX_SetPresetByIndex = function(track, fx, index)
    local f = fx_at(track, fx)
    local preset = (f.presets or {})[index + 1]
    if not preset then return false end
    for i, value in ipairs(preset.values) do f.params[i].value = value end
    f.preset = index
    return true
  end,
  TrackFX_SetPreset = function(track, fx, name)
    local f = fx_at(track, fx)
    for i, preset in ipairs(f.presets or {}) do
      if preset.name == name then return fake.TrackFX_SetPresetByIndex(track, fx, i - 1) end
    end
    return false
  end,
  TrackFX_GetNamedConfigParm = function(track, fx, key)
    local f = fx_at(track, fx)
    if not f then return false, "" end
    if key:match("^BAND") then
      local plugin = FAKE_PLUGINS["ReaEQ (bands)"]
      local value = (f.eq or {})[key] or plugin.named[key]
      return value ~= nil, value or ""
    end
    -- The plugin state as a chunk: every parameter value and the preset index.
    if key == "vst_chunk" then
      local values = {}
      for _, p in ipairs(f.params) do values[#values + 1] = string.format("%.17g", p.value) end
      return true, table.concat(values, ",") .. ";" .. tostring(f.preset or -1)
    end
    if key == "container_count" then
      if not f.children then return false, "" end
      return true, tostring(#f.children)
    end
    local item = key:match("^container_item%.(%d+)$")
    if item then
      if not f.children or not f.children[tonumber(item) + 1] then return false, "" end
      local path = fx_path(track, fx)
      path[#path + 1] = tonumber(item) + 1
      return true, tostring(fx_address(track, path))
    end
    local value = f.named[key]
    if value == nil then
      if key:match("^param%.%d+%.") then return true, "0" end
      return false, ""
    end
    return true, tostring(value)
  end,
  TrackFX_SetNamedConfigParm = function(track, fx, key, value)
    local f = fx_at(track, fx)
    if not f then return false end
    if key:match("^BAND") then
      local named = f.eq or {}
      if named[key] == nil and not FAKE_PLUGINS["ReaEQ (bands)"].named[key] then return false end
      named[key], f.eq = value, named
      return false -- REAPER 7.86 sets these but returns false
    end
    if key == "vst_chunk" then
      local values, preset = value:match("^(.*);(%-?%d+)$")
      local i = 0
      for v in values:gmatch("[^,]+") do i = i + 1; f.params[i].value = tonumber(v) end
      f.preset = tonumber(preset)
      return true
    end
    f.named[key] = value
    return true
  end,
  -- Track note names: an exact channel entry wins over the omni (-1) name of the same pitch.
  GetTrackMIDINoteNameEx = function(_, track, pitch, chan)
    local names = track and track.note_names or {}
    local name = names[chan .. ":" .. pitch]
    if name == nil and chan >= 0 then name = names["-1:" .. pitch] end
    return name or ""
  end,
  SetTrackMIDINoteNameEx = function(_, track, pitch, chan, name)
    if not track then return false end
    track.note_names[chan .. ":" .. pitch] = name
    return true
  end,
  TrackFX_GetIOSize = function() return 2, 2, 2 end,
  -- Pin mappings: each FX pin reads a bitmask of channels; by default pin N reads channel N + 1.
  TrackFX_GetPinMappings = function(track, fx, is_output, pin)
    local f = fx_at(track, fx)
    local stored = f and f.pins and f.pins[is_output .. ":" .. pin]
    return stored or (1 << pin), 0
  end,
  TrackFX_SetPinMappings = function(track, fx, is_output, pin, low)
    local f = fx_at(track, fx)
    if not f then return false end
    f.pins = f.pins or {}
    f.pins[is_output .. ":" .. pin] = low
    return true
  end,
  TrackFX_GetNumParams = function(track, fx) return #fx_at(track, fx).params end,
  TrackFX_GetParamName = function(track, fx, param) return true, fx_at(track, fx).params[param + 1].spec.name end,
  TrackFX_GetParam = function(track, fx, param)
    return fx_at(track, fx).params[param + 1].value, 0, 1
  end,
  TrackFX_GetParamNormalized = function(track, fx, param) return fx_at(track, fx).params[param + 1].value end,
  TrackFX_SetParamNormalized = function(track, fx, param, value)
    if value < 0 or value > 1 then return false end
    fx_at(track, fx).params[param + 1].value = value
    return true
  end,
  TrackFX_FormatParamValueNormalized = function(track, fx, param, value)
    local spec = fx_at(track, fx).params[param + 1].spec
    local text = (not spec.formats_only or value == spec.formats_only) and spec.format(value) or nil
    return text ~= nil, text
  end,
  TrackFX_GetFormattedParamValue = function(track, fx, param)
    local p = fx_at(track, fx).params[param + 1]
    return true, p.spec.format(p.value) or "-inf dB"
  end,
  GetFXEnvelope = function(track, fx, param, create)
    local p = fx_at(track, fx).params[param + 1]
    if not p.env and create then p.env = new_envelope("PARMENV", p.spec and p.spec.name or "param") end
    return p.env
  end,

  -- Automation envelopes (amplitude scaling: envelope values equal gains).
  GetTrackEnvelopeByName = function(track, name) return track.envelopes[name] end,
  GetEnvelopeStateChunk = function(env) return true, envelope_chunk(env) end,
  -- Reads back ACT, VIS and which automation items (pool and position) are still there.
  SetEnvelopeStateChunk = function(env, chunk)
    env.act = tonumber(chunk:match("\n%s*ACT%s+(%d)")) or env.act
    env.vis = tonumber(chunk:match("\n%s*VIS%s+(%d)")) or env.vis
    local kept = {}
    for _, ai in ipairs(env.ai) do
      for id, pos in chunk:gmatch("POOLEDENVINST%s+(%-?%d+)%s+([%d%.%-e]+)") do
        if tonumber(id) == ai.pool and math.abs(tonumber(pos) - ai.position) < 1e-6 then
          kept[#kept + 1] = ai
          break
        end
      end
    end
    env.ai = kept
    return true
  end,
  CountEnvelopePoints = function(env) return #env.points end,
  GetEnvelopeScalingMode = function() return 0 end,
  ScaleFromEnvelopeMode = function(_, value) return value end,
  ScaleToEnvelopeMode = function(_, value) return value end,
  GetEnvelopePoint = function(env, index)
    local p = env.points[index + 1]
    if not p then return false end
    return true, p.time, p.value, p.shape, p.tension, false
  end,
  DeleteEnvelopePointRange = function(env, from, to)
    for i = #env.points, 1, -1 do
      local t = env.points[i].time
      if t >= from and t < to then table.remove(env.points, i) end
    end
    return true
  end,
  InsertEnvelopePoint = function(env, time, value, shape, tension)
    table.insert(env.points, { time = time, value = value, shape = shape, tension = tension or 0 })
    return true
  end,
  Envelope_SortPoints = function(env)
    table.sort(env.points, function(a, b) return a.time < b.time end)
    return true
  end,

  -- Media items and sources.
  PCM_Source_CreateFromFile = function(path)
    local file = io.open(path, "rb")
    if not file then return nil end
    file:close()
    -- A MIDI file reports its length in quarter notes, as REAPER does.
    if path:lower():match("%.mid$") then return { path = path, length = 498, qn = true, channels = 0 } end
    return { path = path, length = 2.5, channels = 2 }
  end,
  -- An offline source reports length 0, like REAPER.
  GetMediaSourceLength = function(source) return source.offline and 0 or source.length, source.qn == true end,
  GetMediaSourceFileName = function(source) return source.path end,
  GetMediaSourceNumChannels = function(source) return source.channels end,
  AddMediaItemToTrack = function(track)
    local item = userdata { track = track, takes = {}, info = { D_POSITION = 0, D_LENGTH = 0, D_VOL = 1, B_MUTE = 0 } }
    table.insert(track.items, item)
    return item
  end,
  AddTakeToMediaItem = function(item)
    local take = userdata { name = "", item = item, stretch = {}, markers = {}, fx = {},
      info = { D_STARTOFFS = 0, D_PAN = 0, I_CHANMODE = 0, D_VOL = 1, D_PLAYRATE = 1 } }
    table.insert(item.takes, take)
    item.active = take
    return take
  end,
  GetMediaItemNumTakes = function(item) return #item.takes end,
  GetMediaItemTake = function(item, index)
    local take = item.takes[index + 1]
    if take and not take.empty then return take end
  end,
  SetActiveTake = function(take) take.item.active = take end,
  -- Splits like REAPER: the right part starts at `time` and plays on in the source.
  SplitMediaItem = function(item, time)
    local start, length = item.info.D_POSITION, item.info.D_LENGTH
    if time <= start or time >= start + length then return nil end
    local right = userdata { track = item.track, takes = {}, info = {} }
    for key, value in pairs(item.info) do right.info[key] = value end
    for _, take in ipairs(item.takes) do
      local copy = userdata { name = take.name, source = take.source, item = right, stretch = {}, markers = {}, info = {} }
      for key, value in pairs(take.info) do copy.info[key] = value end
      copy.info.D_STARTOFFS = take.info.D_STARTOFFS + (time - start) * (take.info.D_PLAYRATE or 1)
      table.insert(right.takes, copy)
      if item.active == take then right.active = copy end
    end
    right.info.D_POSITION = time
    right.info.D_LENGTH = start + length - time
    item.info.D_LENGTH = time - start
    for i, candidate in ipairs(item.track.items) do
      if candidate == item then table.insert(item.track.items, i + 1, right) break end
    end
    return right
  end,
  GetTakeNumStretchMarkers = function(take) return #take.stretch end,
  GetTakeStretchMarker = function(take, index)
    local m = take.stretch[index + 1]
    if not m then return -1 end
    return index, m.pos, m.srcpos
  end,
  SetTakeStretchMarker = function(take, _, pos, srcpos)
    table.insert(take.stretch, { pos = pos, srcpos = srcpos or pos })
    table.sort(take.stretch, function(a, b) return a.pos < b.pos end)
    return #take.stretch - 1
  end,
  DeleteTakeStretchMarkers = function(take, index, count)
    for _ = 1, count or 1 do table.remove(take.stretch, index + 1) end
    return count or 1
  end,
  GetNumTakeMarkers = function(take) return #take.markers end,
  GetTakeMarker = function(take, index)
    local m = take.markers[index + 1]
    if not m then return -1, "", 0 end
    return m.srcpos, m.name, m.color
  end,
  SetTakeMarker = function(take, _, name, srcpos, color)
    table.insert(take.markers, { name = name, srcpos = srcpos, color = color or 0 })
    table.sort(take.markers, function(a, b) return a.srcpos < b.srcpos end)
    return #take.markers - 1
  end,
  DeleteTakeMarker = function(take, index) return table.remove(take.markers, index + 1) ~= nil end,
  SetMediaItemTake_Source = function(take, source)
    -- A file named empty.lane turns the take into an empty take lane (#227).
    take.empty = source.path:match("empty%.lane$") ~= nil
    take.source = source
    take.name = source.path:match("[^/]*$")
  end,
  GetMediaItemTake_Source = function(take) return take.source end,
  GetActiveTake = function(item)
    local take = item.active or item.takes[1]
    if take and not take.empty then return take end
  end,
  GetTakeName = function(take) return take.name end,
  GetMediaItemTakeInfo_Value = function(take, key) return take.info[key] or 0 end,
  SetMediaItemTakeInfo_Value = function(take, key, value) take.info[key] = value return true end,
  GetMediaItemInfo_Value = function(item, key)
    if key == "B_UISEL" then return item.selected and 1 or 0 end
    if key == "I_CURTAKE" then
      for i, take in ipairs(item.takes) do
        if take == item.active then return i - 1 end
      end
      return 0
    end
    return item.info[key] or 0
  end,
  SetMediaItemInfo_Value = function(item, key, value)
    -- Like REAPER, I_CURTAKE chooses the active lane by index, an empty one included.
    if key == "I_CURTAKE" then
      if not item.takes[value + 1] then return false end
      item.active = item.takes[value + 1]
      return true
    end
    item.info[key] = value
    if key == "B_UISEL" then item.selected = value ~= 0 end
    return true
  end,
  CountMediaItems = function()
    local count = 0
    for _, track in ipairs(project.tracks) do count = count + #track.items end
    return count
  end,
  GetMediaItem = function(_, index)
    for _, track in ipairs(project.tracks) do
      if index < #track.items then return track.items[index + 1] end
      index = index - #track.items
    end
  end,
  kbd_enumerateActions = function(_, index)
    local action = fake_actions[index + 1]
    return action and action.id or 0, action and action.name or ""
  end,
  CountTrackMediaItems = function(track) return #track.items end,
  GetTrackMediaItem = function(track, index) return track.items[index + 1] end,
  DeleteTrackMediaItem = function(track, item)
    for i, candidate in ipairs(track.items) do
      if candidate == item then table.remove(track.items, i) return true end
    end
    return false
  end,
  UpdateItemInProject = function() end,
  GetMediaItem_Track = function(item) return item.track end,
  -- Only items are validated here: true while the item is still on its track.
  ValidatePtr2 = function(_, item)
    for _, candidate in ipairs(item.track.items) do if candidate == item then return true end end
    return false
  end,
  TakeIsMIDI = function(take) return take.midi ~= nil end,

  -- Audio accessors: every audio take plays a 1 kHz sine at half scale. A take's accessor reads
  -- the raw source from the item start; a track's reads project time (its items, silence between
  -- them) with take volume and take FX (here each FX halves the level), muted items left out.
  CreateTakeAudioAccessor = function(take) return { take = take } end,
  CreateTrackAudioAccessor = function(track) return { track = track } end,
  DestroyAudioAccessor = function(accessor) accessor.destroyed = true end,
  -- Like REAPER, a track's accessor starts at its first item.
  GetAudioAccessorStartTime = function(accessor)
    if accessor.take then return 0 end
    local first
    for _, item in ipairs(accessor.track.items) do
      first = math.min(first or math.huge, item.info.D_POSITION)
    end
    return first or 0
  end,
  GetAudioAccessorEndTime = function(accessor)
    if accessor.take then return accessor.take.item.info.D_LENGTH end
    local last = 0
    for _, item in ipairs(accessor.track.items) do
      last = math.max(last, item.info.D_POSITION + item.info.D_LENGTH)
    end
    return last
  end,
  GetAudioAccessorSamples = function(accessor, rate, channels, start, count, buffer)
    local function playing(take, time)
      -- A source whose file name starts with "gap" is silent from 1 s to 2 s of the item.
      local name = take.source and take.source.path:match("[^/]*$") or ""
      if name:find("^gap") and time >= 1 and time < 2 then return false end
      -- A source whose file name starts with "hits" plays 0.2 s hits every 0.5 s, from 0.5 s.
      if name:find("^hits") then return time >= 0.5 and time % 0.5 < 0.2 end
      return time >= 0 and time < take.item.info.D_LENGTH
    end
    local function gain(time)
      if accessor.take then return playing(accessor.take, time) and 1 or 0 end
      local sum = 0
      for _, item in ipairs(accessor.track.items) do
        local take = item.active or item.takes[1]
        local at = time - item.info.D_POSITION
        if take and not take.midi and item.info.B_MUTE ~= 1 and at < item.info.D_LENGTH
          and playing(take, at) then
          sum = sum + take.info.D_VOL * 0.5 ^ #take.fx
        end
      end
      return sum
    end
    for frame = 0, count - 1 do
      local time = start + frame / rate
      local value = gain(time) * 0.5 * math.sin(2 * math.pi * 1000 * time)
      for channel = 1, channels do buffer[frame * channels + channel] = value end
    end
    return 1
  end,
  -- reaper.array: a fixed-size buffer of numbers, indexed from 1.
  new_array = function(size)
    local values = {}
    for i = 1, size do values[i] = 0 end
    local array = setmetatable({}, {
      __index = function(_, key) return values[key] end,
      __newindex = function(_, key, value) values[key] = value end,
      __len = function() return size end,
    })
    rawset(array, "clear", function(value) for i = 1, size do values[i] = value or 0 end end)
    rawset(array, "table", function(offset, count)
      offset, count = offset or 1, count or size - (offset or 1) + 1
      return table.move(values, offset, offset + count - 1, 1, {})
    end)
    return array
  end,

  -- MIDI: 960 ticks per quarter note at the constant project tempo.
  CreateNewMIDIItemInProj = function(track, start, stop)
    local item = fake.AddMediaItemToTrack(track)
    item.info.D_POSITION, item.info.D_LENGTH = start, stop - start
    local take = fake.AddTakeToMediaItem(item)
    take.midi = { notes = {}, ccs = {}, texts = {} }
    return item
  end,
  MIDI_GetPPQPosFromProjTime = function(take, time)
    return (time - take.item.info.D_POSITION) * fake_bpm() / 60 * 960
  end,
  MIDI_GetProjTimeFromPPQPos = function(take, ppq)
    return take.item.info.D_POSITION + ppq / 960 * 60 / fake_bpm()
  end,
  MIDI_GetProjQNFromPPQPos = function(take, ppq)
    return take.item.info.D_POSITION * fake_bpm() / 60 + ppq / 960
  end,
  MIDI_GetPPQPosFromProjQN = function(take, qn)
    return (qn - take.item.info.D_POSITION * fake_bpm() / 60) * 960
  end,
  -- Item chunks are opaque here: the chunk names a snapshot of the item that SetItemStateChunk restores.
  GetItemStateChunk = function(item)
    fake_snapshots = fake_snapshots or {}
    local id = #fake_snapshots + 1
    local takes = {}
    for _, take in ipairs(item.takes) do
      takes[#takes + 1] = { name = take.name, source = take.source, info = take.info, midi = take.midi }
    end
    fake_snapshots[id] = { info = item.info, takes = takes }
    return true, "<ITEM\n  FAKEITEM " .. id .. "\n>\n"
  end,
  SetItemStateChunk = function(item, chunk)
    local snapshot = fake_snapshots[tonumber(chunk:match("FAKEITEM (%d+)"))]
    if not snapshot then return false end
    local function copy(value)
      if type(value) ~= "table" then return value end
      local out = {}
      for k, v in pairs(value) do out[k] = copy(v) end
      return out
    end
    item.info = copy(snapshot.info)
    item.takes = {}
    for _, saved in ipairs(snapshot.takes) do
      local take = userdata { name = saved.name, source = saved.source, item = item, stretch = {}, markers = {}, fx = {},
        info = copy(saved.info), midi = copy(saved.midi) }
      table.insert(item.takes, take)
      item.active = take
    end
    return true
  end,
  CountTakes = function(item) return #item.takes end,
  GetTake = function(item, index) return item.takes[index + 1] end,
  TimeMap2_timeToQN = function(_, time) return time * fake_bpm() / 60 end,
  TimeMap_QNToTime = function(qn) return qn * 60 / fake_bpm() end,
  -- The raw event list: notes as note on/off pairs, CC and text events, each with a tick delta.
  MIDI_GetAllEvts = function(take)
    local list = {}
    for _, n in ipairs(take.midi.notes) do
      local flags = n.muted and 2 or 0
      list[#list + 1] = { ppq = n.s, order = 1, flags = flags, msg = string.char(0x90 | n.chan, n.pitch, n.vel) }
      list[#list + 1] = { ppq = n.e, order = 0, flags = flags, msg = string.char(0x80 | n.chan, n.pitch, 0) }
    end
    for _, c in ipairs(take.midi.ccs) do
      local msg = string.char(c.chanmsg | c.chan, c.msg2)
      if c.chanmsg ~= 0xC0 and c.chanmsg ~= 0xD0 then msg = msg .. string.char(c.msg3) end
      list[#list + 1] = { ppq = c.ppq, order = 1, flags = c.muted and 2 or 0, msg = msg }
    end
    for _, t in ipairs(take.midi.texts) do
      list[#list + 1] = { ppq = t.ppq, order = 1, flags = t.muted and 2 or 0, msg = "\xFF" .. string.char(t.type) .. t.msg }
    end
    table.sort(list, function(a, b) if a.ppq ~= b.ppq then return a.ppq < b.ppq end return a.order < b.order end)
    local out, last = {}, 0
    for _, e in ipairs(list) do
      local ppq = math.floor(e.ppq + 0.5)
      out[#out + 1] = string.pack("<i4Bs4", ppq - last, e.flags, e.msg)
      last = ppq
    end
    return true, table.concat(out)
  end,
  MIDI_SetAllEvts = function(take, raw)
    local midi = { notes = {}, ccs = {}, texts = {} }
    local open, tick, pos = {}, 0, 1
    while pos <= #raw do
      local offset, flags, len, at = string.unpack("<i4Bi4", raw, pos)
      local msg = raw:sub(at, at + len - 1)
      pos, tick = at + len, tick + offset
      local status, kind = msg:byte(1), msg:byte(1) & 0xF0
      if status == 0xFF then
        table.insert(midi.texts, { ppq = tick, muted = flags & 2 ~= 0, type = msg:byte(2), msg = msg:sub(3) })
      elseif kind == 0x90 and msg:byte(3) > 0 then
        local key = (status & 0xF) .. ":" .. msg:byte(2)
        open[key] = open[key] or {}
        table.insert(open[key], { muted = flags & 2 ~= 0, s = tick, chan = status & 0xF, pitch = msg:byte(2), vel = msg:byte(3) })
      elseif kind == 0x80 or kind == 0x90 then
        local note = table.remove(open[(status & 0xF) .. ":" .. msg:byte(2)] or {}, 1)
        if note then note.e = tick table.insert(midi.notes, note) end
      else
        table.insert(midi.ccs, { ppq = tick, muted = flags & 2 ~= 0, chanmsg = kind, chan = status & 0xF,
          msg2 = msg:byte(2), msg3 = msg:byte(3) or 0, shape = 0, tension = 0 })
      end
    end
    take.midi = midi
    return true
  end,
  MIDI_CountEvts = function(take)
    local m = take.midi
    return #m.notes + #m.ccs + #m.texts, #m.notes, #m.ccs, #m.texts
  end,
  MIDI_GetNote = function(take, index)
    local n = take.midi.notes[index + 1]
    if not n then return false end
    return true, n.sel, n.muted, n.s, n.e, n.chan, n.pitch, n.vel
  end,
  MIDI_InsertNote = function(take, sel, muted, s, e, chan, pitch, vel)
    table.insert(take.midi.notes, { sel = sel, muted = muted, s = s, e = e, chan = chan, pitch = pitch, vel = vel })
    return true
  end,
  MIDI_SetNote = function(take, index, sel, muted, s, e, chan, pitch, vel)
    local n = take.midi.notes[index + 1]
    if not n then return false end
    local function keep(value, current) if value == nil or (type(value) == "number" and value < 0) then return current end return value end
    n.sel, n.muted = keep(sel, n.sel), keep(muted, n.muted)
    n.s, n.e, n.chan, n.pitch, n.vel = keep(s, n.s), keep(e, n.e), keep(chan, n.chan), keep(pitch, n.pitch), keep(vel, n.vel)
    return true
  end,
  MIDI_DeleteNote = function(take, index) return table.remove(take.midi.notes, index + 1) ~= nil end,
  MIDI_Sort = function(take)
    local function by(key) return function(a, b) return a[key] < b[key] end end
    table.sort(take.midi.notes, by("s"))
  end,
  MIDI_GetCC = function(take, index)
    local c = take.midi.ccs[index + 1]
    if not c then return false end
    return true, c.sel, c.muted, c.ppq, c.chanmsg, c.chan, c.msg2, c.msg3
  end,
  -- Inserting keeps the events in time order, like REAPER.
  MIDI_InsertCC = function(take, sel, muted, ppq, chanmsg, chan, msg2, msg3)
    local list, at = take.midi.ccs, #take.midi.ccs + 1
    for i, c in ipairs(list) do if c.ppq > ppq then at = i break end end
    table.insert(list, at, { sel = sel, muted = muted, ppq = ppq, chanmsg = chanmsg, chan = chan, msg2 = msg2,
      msg3 = msg3, shape = 0, tension = 0 })
    return true
  end,
  MIDI_GetCCShape = function(take, index)
    local c = take.midi.ccs[index + 1]
    if not c then return false end
    return true, c.shape, c.tension
  end,
  MIDI_SetCCShape = function(take, index, shape, tension)
    local c = take.midi.ccs[index + 1]
    if not c then return false end
    c.shape, c.tension = shape, tension
    return true
  end,
  MIDI_DeleteCC = function(take, index) return table.remove(take.midi.ccs, index + 1) ~= nil end,
  MIDI_GetTextSysexEvt = function(take, index)
    local t = take.midi.texts[index + 1]
    if not t then return false end
    return true, t.sel, t.muted, t.ppq, t.type, t.msg
  end,
  MIDI_InsertTextSysexEvt = function(take, sel, muted, ppq, kind, msg)
    local list, at = take.midi.texts, #take.midi.texts + 1
    for i, t in ipairs(list) do if t.ppq > ppq then at = i break end end
    table.insert(list, at, { sel = sel, muted = muted, ppq = ppq, type = kind, msg = msg })
    return true
  end,
  MIDI_DeleteTextSysexEvt = function(take, index) return table.remove(take.midi.texts, index + 1) ~= nil end,
  -- Every fake source peaks at 0.5, so the gain that reaches the target is target / 0.5.
  CalculateNormalization = function(_, _, target_db) return 10 ^ (target_db / 20) / 0.5 end,

  -- Project info, tempo map and time conversion.
  GetProjectName = function() return "fake-project.rpp" end,
  Master_GetPlayRate = function() return project.play_rate or 1 end,
  -- Project tabs (see `projects`).
  EnumProjects = function(index)
    local tab = (index == nil or index < 0) and project or projects[index + 1]
    if not tab then return nil end
    return tab, tab.path or "/fake/project.rpp"
  end,
  -- Opening a project only remembers its path: the fake does not parse .rpp files.
  -- Of a project file's content only the saved render rate is read.
  Main_openProject = function(path)
    project.path = path:gsub("^noprompt:", "")
    local file = io.open(project.path, "rb")
    if not file then return end
    local rate = file:read("a"):match("RENDER_FMT %d+ %d+ (%d+)")
    file:close()
    if rate then project.info.RENDER_SRATE = tonumber(rate) end
  end,

  -- Project notes and ExtState. Like a reopened project in REAPER, notes come back with CR LF
  -- line ends and project ExtState keys in upper case (found in any case); an empty value removes
  -- a key.
  GetSetProjectNotes = function(_, set, notes)
    if set then project.notes = notes:gsub("\r?\n", "\r\n") end
    return project.notes or ""
  end,
  SetProjExtState = function(_, section, key, value)
    key = key:upper()
    project.ext = project.ext or {}
    local keys = project.ext[section] or {}
    project.ext[section] = keys
    for i, entry in ipairs(keys) do
      if entry.key == key then
        if value == "" then table.remove(keys, i) else entry.value = value end
        return 1
      end
    end
    if value ~= "" then table.insert(keys, { key = key, value = value }) end
    return 1
  end,
  GetProjExtState = function(_, section, key)
    key = key:upper()
    for _, entry in ipairs((project.ext or {})[section] or {}) do
      if entry.key == key then return #entry.value, entry.value end
    end
    return 0, ""
  end,
  EnumProjExtState = function(_, section, index)
    local entry = ((project.ext or {})[section] or {})[index + 1]
    if not entry then return false, "", "" end
    return true, entry.key, entry.value
  end,
  SetExtState = function(section, key, value)
    fake_ext[section .. "/" .. key] = value
  end,
  GetExtState = function(section, key) return fake_ext[section .. "/" .. key] or "" end,
  HasExtState = function(section, key) return fake_ext[section .. "/" .. key] ~= nil end,
  DeleteExtState = function(section, key) fake_ext[section .. "/" .. key] = nil end,
  Audio_IsRunning = function() return 1 end,
  -- Saving writes the open project's file, so a test can tell whether it was written.
  Main_SaveProject = function()
    project.dirty = false
    local file = project.path and io.open(project.path, "ab")
    if file then
      file:write("saved\n")
      file:close()
    end
  end,
  -- Saving a copy writes the file like REAPER does, and leaves the project's own path alone.
  Main_SaveProjectEx = function(_, path)
    -- A test asks for the silent failure REAPER can have with this file name.
    if path:find("reaper-refuses", 1, true) then return end
    local file = io.open(path, "wb")
    if file then
      file:write("<REAPER_PROJECT\n>\n")
      file:close()
    end
  end,
  GetProjectLength = function()
    local length = 0
    for _, track in ipairs(project.tracks) do
      for _, item in ipairs(track.items) do
        length = math.max(length, item.info.D_POSITION + item.info.D_LENGTH)
      end
    end
    return length
  end,
  GetSetProjectInfo = function(_, key, value, set)
    -- Like REAPER, changing a render setting marks the project changed (restoring it does not clean it).
    if set and key:find("^RENDER_") and (project.info[key] or 0) ~= value then project.dirty = true end
    if set then project.info[key] = value end
    return project.info[key] or 0
  end,
  GetSetProjectInfo_String = function(_, key, value, set)
    project.strings = project.strings or {}
    if key == "RENDER_TARGETS" and not set then return true, table.concat(fake_render_targets(), ";") end
    if set and key:find("^RENDER_") and (project.strings[key] or "") ~= value then project.dirty = true end
    if set then project.strings[key] = value end
    -- Like REAPER, choosing MP3 also sets a render sample rate where the project had none.
    if set and key == "RENDER_FORMAT" and value:find("^bDNw") and (project.info.RENDER_SRATE or 0) == 0 then
      project.info.RENDER_SRATE = 44100
    end
    return true, project.strings[key] or ""
  end,
  -- Region render matrix: the tracks each region renders, by region number.
  EnumRegionRenderMatrix = function(_, region, index)
    return ((project.matrix or {})[region] or {})[index + 1]
  end,
  SetRegionRenderMatrix = function(_, region, track, flag)
    project.matrix = project.matrix or {}
    local row = project.matrix[region] or {}
    for i = #row, 1, -1 do if row[i] == track then table.remove(row, i) end end
    if flag > 0 then
      table.insert(row, track)
      table.sort(row, function(a, b)
        local function order(t) return t == master and -1 or index_of(t) end
        return order(a) < order(b)
      end)
    end
    project.matrix[region] = row
  end,
  CountTempoTimeSigMarkers = function(p) return #resolve_project(p).tempos end,
  DeleteTempoTimeSigMarker = function(p, index) return table.remove(resolve_project(p).tempos, index + 1) ~= nil end,
  SetTempoTimeSigMarker = function(p, _, time, _, _, bpm, numerator, denominator)
    local tempos = resolve_project(p).tempos
    table.insert(tempos, { time = time, bpm = bpm, num = numerator, den = denominator })
    table.sort(tempos, function(a, b) return a.time < b.time end)
    return true
  end,
  GetTempoTimeSigMarker = function(p, index)
    local m = resolve_project(p).tempos[index + 1]
    if not m then return false end
    return true, m.time, 0, 0, m.bpm, m.num, m.den, false
  end,
  -- The signature and tempo in effect at a time: the last marker at or before it (0 keeps the signature).
  TimeMap_GetTimeSigAtTime = function(_, time)
    local num, den, bpm = 4, 4, 120
    for _, m in ipairs(project.tempos) do
      if m.time > (time or 0) + 1e-9 then break end
      if m.num and m.num > 0 then num, den = m.num, m.den end
      bpm = m.bpm
    end
    return num, den, bpm
  end,
  TimeMap2_GetDividedBpmAtTime = function(_, time)
    local bpm, denominator = 120, 4
    for _, marker in ipairs(project.tempos) do
      if marker.time > (time or 0) + 1e-9 then break end
      bpm = marker.bpm
      if marker.den and marker.den > 0 then denominator = marker.den end
    end
    return bpm * denominator / 4
  end,
  GetSetProjectGrid = function() return 1, 0.25, 0, 0 end,
  TimeMap2_QNToTime = function(_, quarter_notes)
    local bpm = project.tempos[1] and project.tempos[1].bpm or 120
    return quarter_notes * 60 / bpm
  end,
  TimeMap2_timeToBeats = function(_, time)
    local bpm = project.tempos[1] and project.tempos[1].bpm or 120
    local total = time * bpm / 60
    local measures = math.floor(total / 4)
    return total - measures * 4, measures
  end,
  -- A constant tempo in 4/4, like the other conversions here.
  TimeMap2_beatsToTime = function(_, beats, measures)
    local bpm = project.tempos[1] and project.tempos[1].bpm or 120
    return ((measures or 0) * 4 + beats) * 60 / bpm
  end,

  -- Markers and regions.
  ColorToNative = function(r, g, b) return r | (g << 8) | (b << 16) end,
  ColorFromNative = function(color) return color & 0xff, (color >> 8) & 0xff, (color >> 16) & 0xff end,
  GetTrackColor = function(track) return track.info.I_CUSTOMCOLOR or 0 end,
  SetTrackColor = function(track, color) track.info.I_CUSTOMCOLOR = color | 0x1000000 end,

  -- Audio and MIDI inputs of the fake machine.
  GetNumAudioInputs = function() return 2 end,
  GetInputChannelName = function(index) return "In " .. (index + 1) end,
  GetNumMIDIInputs = function() return 1 end,
  GetMIDIInputName = function(device)
    if device == 0 then return true, "Fake MIDI In" end
    return false, ""
  end,
  AddProjectMarker2 = function(_, is_region, position, region_end, name, _, color)
    table.insert(project.markers, { is_region = is_region, position = position,
      region_end = region_end, name = name, number = #project.markers + 1, color = color })
    table.sort(project.markers, function(a, b) return a.position < b.position end)
    return #project.markers - 1
  end,
  DeleteProjectMarkerByIndex = function(_, index)
    return table.remove(project.markers, index + 1) ~= nil
  end,
  SetProjectMarker4 = function(_, number, is_region, position, region_end, name, color, flags)
    for _, m in ipairs(project.markers) do
      if m.number == number and m.is_region == is_region then
        m.position, m.region_end = position, region_end
        m.name = (flags & 1 ~= 0) and "" or name
        if color ~= 0 then m.color = color end
        table.sort(project.markers, function(a, b) return a.position < b.position end)
        return true
      end
    end
    return false
  end,
  DeleteProjectMarker = function(_, number, is_region)
    for i, m in ipairs(project.markers) do
      if m.number == number and m.is_region == is_region then
        table.remove(project.markers, i)
        return true
      end
    end
    return false
  end,
  -- Enumeration indices of the last marker at or before a time and of the region around it.
  GetLastMarkerAndCurRegion = function(_, time)
    local marker, region = -1, -1
    for i, m in ipairs(project.markers) do
      if not m.is_region and m.position <= time then marker = i - 1 end
      if m.is_region and m.position <= time and time < m.region_end then region = i - 1 end
    end
    return marker, region
  end,
  SectionFromUniqueID = function(id) return { id = id } end,
  kbd_enumerateActions = function(_, index)
    local action = fake_actions[index + 1]
    if not action then return 0, "" end
    return action.id, action.name
  end,
  kbd_getTextFromCmd = function(id)
    local action = fake_action(id)
    return action and action.name or ""
  end,
  GetToggleCommandStateEx = function(_, id)
    local action = fake_action(id)
    return action and action.toggle or -1
  end,
  NamedCommandLookup = function(name)
    for _, action in ipairs(fake_actions) do
      if action.named and "_" .. action.named == name then return action.id end
    end
    return 0
  end,
  ReverseNamedCommandLookup = function(id)
    local action = fake_action(id)
    return action and action.named or nil
  end,
  EnumProjectMarkers3 = function(_, index)
    local m = project.markers[index + 1]
    if not m then return 0 end
    return index + 1, m.is_region, m.position, m.region_end, m.name, m.number, m.color
  end,
}

-- Take FX work like track FX on the take's own chain (the fake keeps it in take.fx).
local take_fx = {}
for name, fn in pairs(fake) do
  local suffix = name:match("^TrackFX_(.+)$")
  if suffix then take_fx["TakeFX_" .. suffix] = fn end
end
for name, fn in pairs(take_fx) do fake[name] = fake[name] or fn end
fake.TakeFX_CopyToTake = fake.TrackFX_CopyToTrack
fake.TakeFX_GetEnvelope = fake.GetFXEnvelope

reaper = setmetatable(fake, {
  __index = function(_, name)
    error("fake reaper: reaper." .. name .. " is not implemented", 2)
  end,
})

local separator = package.config:sub(1, 1)
local function stop_requested()
  local file = io.open(ipc_dir .. separator .. "stop", "rb")
  if file then file:close() return true end
  return false
end

dofile(bridge_path)
local deadline = os.time() + max_seconds
while deferred and os.time() < deadline and not stop_requested() do
  local step = deferred
  deferred = nil
  step()
  os.execute("sleep 0.01")
end
