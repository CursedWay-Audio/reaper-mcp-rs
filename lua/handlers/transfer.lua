-- Moving items and tracks between open projects and MIDI files: copy_items, copy_tracks, duplicate_items, export_midi_item, import_midi.
-- Loaded by reaper_mcp_handlers.lua with the shared helpers and the handlers table.

local S, handlers = ...

local file_exists, require_int, resolve_track, undo = S.file_exists, S.require_int, S.resolve_track, S.undo

-- Project tabs ---------------------------------------------------------------------------------
-- Tab indexes are the ones list_projects gives. Items are copied through the project handle, so
-- neither tab has to be switched to (the owner's open tab and its unsaved edits stay untouched).
local function project_tab(index, field)
  local i = require_int(index, field, 0)
  local proj = reaper.EnumProjects(i, "")
  if not proj then error(field .. " index is out of range", 0) end
  return proj
end

local function track_of(proj, index, field)
  local i = require_int(index, field, 0)
  local track = reaper.GetTrack(proj, i)
  if not track then error(field .. " index is out of range", 0) end
  return track
end

-- REAPER writes a take's source file relative to the project when it can, so a chunk carried to
-- another project must name every file in full. The chunk keeps one FILE line per file source,
-- in take order.
local function absolute_files(item, chunk)
  local files = {}
  for t = 0, reaper.CountTakes(item) - 1 do
    local take = reaper.GetTake(item, t)
    local source = take and reaper.GetMediaItemTake_Source(take)
    local name = source and reaper.GetMediaSourceFileName(source, "")
    if name and name ~= "" then files[#files + 1] = name end
  end
  local n = 0
  return (chunk:gsub('FILE%s+("[^"]*")', function()
    n = n + 1
    if files[n] then return 'FILE "' .. files[n] .. '"' end
  end))
end

-- Fresh GUIDs: the copy must not share identity with its original (also when both are in one project).
local function strip_guids(chunk)
  return (chunk:gsub("\n%s*I?GUID%s+%b{}", ""):gsub("\n%s*IID%s+%d+", ""))
end

local function note_count(item)
  local take = reaper.GetActiveTake(item)
  if not take or not reaper.TakeIsMIDI(take) then return nil end
  local _, notes = reaper.MIDI_CountEvts(take)
  return notes
end

-- Repeats items of one track after themselves (REAPER's "duplicate items"): `count` copies, each
-- shifted by one more `offset_seconds`. The default offset is the length of the block (first start
-- to last end), so the copies follow it back to back. Copies go through the item state chunk, so
-- takes, MIDI, fades and FX are kept.
local MAX_DUPLICATES = 256

handlers.duplicate_items = function(args)
  local track = resolve_track(args.track)
  local count = args.count == nil and 1 or require_int(args.count, "count", 1)
  if count > MAX_DUPLICATES then error("count must be at most " .. MAX_DUPLICATES, 0) end
  if type(args.items) ~= "table" or #args.items == 0 then error("items must be a non-empty list", 0) end
  local total = reaper.CountTrackMediaItems(track)
  local sources, first, last = {}, math.huge, -math.huge
  for _, index in ipairs(args.items) do
    local i = require_int(index, "items", 0)
    if i >= total then error("item " .. i .. " is out of range", 0) end
    local item = reaper.GetTrackMediaItem(track, i)
    local position = reaper.GetMediaItemInfo_Value(item, "D_POSITION")
    first = math.min(first, position)
    last = math.max(last, position + reaper.GetMediaItemInfo_Value(item, "D_LENGTH"))
    sources[#sources + 1] = item
  end
  local offset = args.offset_seconds
  if offset == nil then offset = last - first end
  if type(offset) ~= "number" then error("offset_seconds must be a number", 0) end
  return undo("duplicate items", function()
    local created = {}
    for n = 1, count do
      for _, item in ipairs(sources) do
        local got, chunk = reaper.GetItemStateChunk(item, "", false)
        if not got then error("REAPER could not read an item", 0) end
        local copy = reaper.AddMediaItemToTrack(track)
        if not reaper.SetItemStateChunk(copy, strip_guids(chunk), false) then
          reaper.DeleteTrackMediaItem(track, copy)
          error("REAPER refused a copy of an item", 0)
        end
        local position = reaper.GetMediaItemInfo_Value(item, "D_POSITION") + n * offset
        reaper.SetMediaItemInfo_Value(copy, "D_POSITION", position)
        reaper.UpdateItemInProject(copy)
        created[#created + 1] = { copy = n, position = position, length = reaper.GetMediaItemInfo_Value(copy, "D_LENGTH") }
      end
    end
    return { created = created, offset_seconds = offset }
  end)
end

local function close(a, b) return math.abs(a - b) < 1e-6 end

local function copy_tempo_map(source_proj, dest_proj)
  for i = reaper.CountTempoTimeSigMarkers(dest_proj) - 1, 0, -1 do reaper.DeleteTempoTimeSigMarker(dest_proj, i) end
  for i = 0, reaper.CountTempoTimeSigMarkers(source_proj) - 1 do
    local _, time, _, _, bpm, num, den, linear = reaper.GetTempoTimeSigMarker(source_proj, i)
    if not reaper.SetTempoTimeSigMarker(dest_proj, -1, time, -1, -1, bpm, num, den, linear) then
      error("REAPER refused the tempo marker at " .. time .. " s", 0)
    end
  end
  reaper.UpdateTimeline()
end

-- Copies one item onto a track of another project, shifted by `offset` seconds. The new item is
-- added to `made`, so that a failed call can take it away again.
local function copy_item(source_proj, dest_proj, item, dest_track, offset, label, warnings, made)
  local got, chunk = reaper.GetItemStateChunk(item, "", false)
  if not got then error("REAPER could not read " .. label, 0) end
  local position = reaper.GetMediaItemInfo_Value(item, "D_POSITION")
  local length = reaper.GetMediaItemInfo_Value(item, "D_LENGTH")
  local copy = reaper.AddMediaItemToTrack(dest_track)
  if made then made[#made + 1] = copy end
  if not reaper.SetItemStateChunk(copy, strip_guids(absolute_files(item, chunk)), false) then
    reaper.DeleteTrackMediaItem(dest_track, copy)
    error("REAPER refused the copy of " .. label, 0)
  end
  -- Times in seconds are kept as they were; a beat-based item converts them at the new tempo.
  reaper.SetMediaItemInfo_Value(copy, "C_BEATATTACHMODE", reaper.GetMediaItemInfo_Value(item, "C_BEATATTACHMODE"))
  reaper.SetMediaItemInfo_Value(copy, "D_POSITION", position + offset)
  reaper.SetMediaItemInfo_Value(copy, "D_LENGTH", length)
  reaper.UpdateItemInProject(copy)
  local entry = {
    position = reaper.GetMediaItemInfo_Value(copy, "D_POSITION"),
    length = reaper.GetMediaItemInfo_Value(copy, "D_LENGTH"),
    time_base = reaper.GetMediaItemInfo_Value(copy, "C_BEATATTACHMODE"),
    notes = note_count(copy),
    source_notes = note_count(item),
  }
  if not close(entry.length, length) then
    warnings[#warnings + 1] = label .. ": length is " .. entry.length .. " s, was " .. length .. " s"
  end
  local qn_before = reaper.TimeMap2_timeToQN(source_proj, position + length) - reaper.TimeMap2_timeToQN(source_proj, position)
  local qn_after = reaper.TimeMap2_timeToQN(dest_proj, entry.position + entry.length) - reaper.TimeMap2_timeToQN(dest_proj, entry.position)
  if not close(qn_before, qn_after) then
    warnings[#warnings + 1] = label .. ": the tempo differs, the copy is " .. qn_after .. " quarter notes long, the original " .. qn_before
  end
  return entry
end

-- Copies items of one track to a track of another open project, whole: position, length, takes,
-- MIDI notes and CC (embedded in the item), fades, volume and time base. The item's state chunk
-- is what REAPER itself saves into a project file, so nothing has to be parsed here.
handlers.copy_items = function(args)
  local source_proj = project_tab(args.source_project, "source_project")
  local dest_proj = project_tab(args.dest_project, "dest_project")
  local source_track = track_of(source_proj, args.source_track, "source_track")
  local dest_track = track_of(dest_proj, args.dest_track, "dest_track")
  local count = reaper.CountTrackMediaItems(source_track)
  local wanted = {}
  if args.items == nil then
    for i = 0, count - 1 do wanted[#wanted + 1] = i end
  else
    if type(args.items) ~= "table" or #args.items == 0 then error("items must be a non-empty list", 0) end
    for _, index in ipairs(args.items) do
      local i = require_int(index, "items", 0)
      if i >= count then error("item " .. i .. " is out of range", 0) end
      wanted[#wanted + 1] = i
    end
  end
  if #wanted == 0 then error("the source track has no items", 0) end
  local offset = args.offset_seconds or 0
  if type(offset) ~= "number" then error("offset_seconds must be a number", 0) end

  reaper.Undo_BeginBlock2(dest_proj)
  local made = {}
  local ok, result = pcall(function()
    local copied, warnings = {}, {}
    -- Notes are stored in quarter notes: at another tempo they play at other times. Opt in, because
    -- it replaces the tempo map of the destination.
    if args.copy_tempo_map == true then copy_tempo_map(source_proj, dest_proj) end
    for _, i in ipairs(wanted) do
      local item = reaper.GetTrackMediaItem(source_track, i)
      local entry = copy_item(source_proj, dest_proj, item, dest_track, offset, "item " .. i, warnings, made)
      entry.source_item = i
      copied[#copied + 1] = entry
    end
    return { copied = copied, warnings = warnings }
  end)
  -- A failed call leaves nothing half-copied (a replaced tempo map stays: undo it in REAPER).
  if not ok then
    for _, copy in ipairs(made) do reaper.DeleteTrackMediaItem(dest_track, copy) end
  end
  reaper.Undo_EndBlock2(dest_proj, "MCP: copy items", -1)
  reaper.MarkProjectDirty(dest_proj)
  reaper.UpdateArrange()
  if not ok then error(result, 0) end
  return result
end

-- Copying tracks ------------------------------------------------------------------------------
local SEND_KEYS = { "D_VOL", "D_PAN", "D_PANLAW", "B_MUTE", "B_PHASE", "B_MONO", "I_SENDMODE", "I_AUTOMODE",
  "I_SRCCHAN", "I_DSTCHAN", "I_MIDIFLAGS" }

-- Lines of a track chunk that carry an identity: each gets a new one.
local GUID_LINES = { ["<TRACK"] = true, TRACKID = true, IGUID = true, FXID = true, EGUID = true }

-- What a track chunk must not take to the copy: items are copied one by one (their files need full
-- paths); receives name their source by track index, so sends are made anew; the data of a freeze
-- holds items of its own; automation items live in pools of the source project; a group number would
-- join the copy to whatever that group is in the destination.
local DROPPED_BLOCKS = { AUXRECV = "receives", ITEM = "items", FREEZE = "freeze", AUXVOLENV = "send_envelopes",
  AUXPANENV = "send_envelopes", AUXMUTEENV = "send_envelopes" }

local function portable_track_chunk(chunk)
  local lines, dropped, depth, guids = {}, {}, 0, {}
  for line in (chunk .. "\n"):gmatch("(.-)\n") do
    local word = line:match("^%s*(%S+)") or ""
    local block = word:sub(1, 1) == "<" and DROPPED_BLOCKS[word:sub(2)]
    if depth > 0 then
      -- A receive written as a chunk holds its envelopes.
      if word:match("^<AUX%u+ENV$") then dropped.send_envelopes = true end
      if word:sub(1, 1) == "<" then depth = depth + 1 elseif word == ">" then depth = depth - 1 end
    elseif block then
      depth = 1
      dropped[block] = true
    elseif word == "GROUP_FLAGS" or word == "GROUP_FLAGS_HIGH" then
      dropped.groups = true
    elseif word == "POOLEDENVINST" then
      dropped.automation_items = true
    elseif word ~= "AUXRECV" and line ~= "" then
      if GUID_LINES[word] then
        line = line:gsub("{[%x%-]+}", function(old)
          guids[old] = guids[old] or reaper.genGuid("")
          return guids[old]
        end)
      end
      lines[#lines + 1] = line
    end
  end
  return table.concat(lines, "\n") .. "\n", dropped
end

local DROPPED_WARNINGS = {
  freeze = "is frozen: the copy has no freeze data and cannot be unfrozen",
  send_envelopes = "has automation on a receive, which is not copied",
  automation_items = "has automation items, which are not copied",
  groups = "was in track groups, which are not copied",
}

-- The wanted tracks, with everything inside each wanted folder, in project order, and for each the
-- number of wanted folders around it (the folder structure of the copy).
local function with_children(proj, indexes)
  if type(indexes) ~= "table" or #indexes == 0 then error("tracks must be a non-empty list", 0) end
  local wanted = {}
  for _, index in ipairs(indexes) do
    track_of(proj, index, "tracks")
    wanted[math.floor(index)] = true
  end
  local selected, open, level = {}, {}, 0
  for i = 0, reaper.CountTracks(proj) - 1 do
    local track = reaper.GetTrack(proj, i)
    -- `open` holds, per folder level, whether that folder is copied.
    local inside, copied_around = false, 0
    for l = 1, level do
      if open[l] then inside, copied_around = true, copied_around + 1 end
    end
    local copy = inside or wanted[i] == true
    if copy then selected[#selected + 1] = { index = i, track = track, level = copied_around } end
    local change = math.floor(reaper.GetMediaTrackInfo_Value(track, "I_FOLDERDEPTH"))
    if change > 0 then
      level = level + 1
      open[level] = copy
    else
      level = math.max(level + change, 0)
    end
  end
  return selected
end

-- The folder level after the last track of a project: above 0 when a folder is never closed.
local function open_folders(proj)
  local level = 0
  for i = 0, reaper.CountTracks(proj) - 1 do
    level = math.max(level + math.floor(reaper.GetMediaTrackInfo_Value(reaper.GetTrack(proj, i), "I_FOLDERDEPTH")), 0)
  end
  return level
end

local function track_name(track)
  local _, name = reaper.GetSetMediaTrackInfo_String(track, "P_NAME", "", false)
  return name
end

-- Sends between the copied tracks are made again; sends to or from other tracks are listed.
local function copy_sends(selected)
  local copy_of = {}
  for _, entry in ipairs(selected) do copy_of[entry.track] = entry.copy end
  local made, skipped = 0, {}
  for _, entry in ipairs(selected) do
    for i = 0, reaper.GetTrackNumSends(entry.track, 0) - 1 do
      local other = reaper.GetTrackSendInfo_Value(entry.track, 0, i, "P_DESTTRACK")
      if copy_of[other] then
        local send = reaper.CreateTrackSend(entry.copy, copy_of[other])
        if send < 0 then error("REAPER could not create a send of " .. track_name(entry.track), 0) end
        for _, key in ipairs(SEND_KEYS) do
          reaper.SetTrackSendInfo_Value(entry.copy, 0, send, key, reaper.GetTrackSendInfo_Value(entry.track, 0, i, key))
        end
        made = made + 1
      else
        skipped[#skipped + 1] = { from = track_name(entry.track), to = track_name(other) }
      end
    end
  end
  for _, entry in ipairs(selected) do
    for i = 0, reaper.GetTrackNumSends(entry.track, -1) - 1 do
      local other = reaper.GetTrackSendInfo_Value(entry.track, -1, i, "P_SRCTRACK")
      if not copy_of[other] then
        skipped[#skipped + 1] = { from = track_name(other), to = track_name(entry.track) }
      end
    end
  end
  return made, skipped
end

-- Copies tracks of one open project to the end of another, neither tab switched: the track chunk
-- (name, color, fader, pan, FX with state, envelopes), the items as copy_items does, the folder
-- structure and the sends between the copied tracks.
handlers.copy_tracks = function(args)
  local source_proj = project_tab(args.source_project, "source_project")
  local dest_proj = project_tab(args.dest_project, "dest_project")
  local selected = with_children(source_proj, args.tracks)

  reaper.Undo_BeginBlock2(dest_proj)
  local first = reaper.CountTracks(dest_proj)
  local closed, closed_depth
  local ok, result = pcall(function()
    local warnings, copied = {}, {}
    if args.copy_tempo_map == true then copy_tempo_map(source_proj, dest_proj) end
    local unclosed = open_folders(dest_proj)
    if unclosed > 0 then
      closed = reaper.GetTrack(dest_proj, first - 1)
      closed_depth = reaper.GetMediaTrackInfo_Value(closed, "I_FOLDERDEPTH")
      reaper.SetMediaTrackInfo_Value(closed, "I_FOLDERDEPTH", closed_depth - unclosed)
    end
    for n, entry in ipairs(selected) do
      local name = track_name(entry.track)
      local got, chunk = reaper.GetTrackStateChunk(entry.track, "", false)
      if not got then error("REAPER could not read the track " .. name, 0) end
      local portable, dropped = portable_track_chunk(chunk)
      local at = first + n - 1
      reaper.InsertTrackInProject(dest_proj, at, 0)
      entry.copy = reaper.GetTrack(dest_proj, at)
      if not reaper.SetTrackStateChunk(entry.copy, portable, false) then
        error("REAPER refused the copy of the track " .. name, 0)
      end
      for _, key in ipairs({ "freeze", "send_envelopes", "automation_items", "groups" }) do
        if dropped[key] then warnings[#warnings + 1] = name .. " " .. DROPPED_WARNINGS[key] end
      end
      local count = reaper.CountTrackMediaItems(entry.track)
      for i = 0, count - 1 do
        copy_item(source_proj, dest_proj, reaper.GetTrackMediaItem(entry.track, i), entry.copy, 0,
          name .. " item " .. i, warnings)
      end
      copied[n] = { source_track = entry.index, dest_track = at, name = name, items = count }
    end
    for n, entry in ipairs(selected) do
      local next_level = selected[n + 1] and selected[n + 1].level or 0
      reaper.SetMediaTrackInfo_Value(entry.copy, "I_FOLDERDEPTH", next_level - entry.level)
    end
    local sends, skipped = copy_sends(selected)
    return { copied = copied, sends = sends, skipped_sends = skipped, warnings = warnings }
  end)
  -- A failed call leaves no half-copied tracks (a replaced tempo map stays: undo it in REAPER).
  if not ok then
    for i = reaper.CountTracks(dest_proj) - 1, first, -1 do reaper.DeleteTrack(reaper.GetTrack(dest_proj, i)) end
    if closed then reaper.SetMediaTrackInfo_Value(closed, "I_FOLDERDEPTH", closed_depth) end
  end
  reaper.TrackList_AdjustWindows(false)
  reaper.Undo_EndBlock2(dest_proj, "MCP: copy tracks", -1)
  reaper.MarkProjectDirty(dest_proj)
  reaper.UpdateArrange()
  if not ok then error(result, 0) end
  return result
end

-- Standard MIDI file ----------------------------------------------------------------------------
-- REAPER's raw MIDI buffer (MIDI_GetAllEvts / MIDI_SetAllEvts) is a list of events, each an int32
-- delta in ticks, a flag byte (1 selected, 2 muted), an int32 length and the message bytes. Text
-- and other meta events begin with 0xFF.

local function vlq(value)
  local bytes = { value & 0x7F }
  value = value >> 7
  while value > 0 do
    table.insert(bytes, 1, (value & 0x7F) | 0x80)
    value = value >> 7
  end
  return string.char(table.unpack(bytes))
end

local function read_vlq(data, pos)
  local value = 0
  for _ = 1, 4 do
    local byte = data:byte(pos)
    if not byte then error("the MIDI file ends in the middle of an event", 0) end
    pos = pos + 1
    value = (value << 7) | (byte & 0x7F)
    if byte < 0x80 then return value, pos end
  end
  error("bad variable-length number in the MIDI file", 0)
end

local function meta(kind, payload) return "\xFF" .. string.char(kind) .. vlq(#payload) .. payload end

local function tempo_meta(bpm) return meta(0x51, string.pack(">I3", math.floor(60000000 / bpm + 0.5))) end

local function signature_meta(num, den)
  local power = 0
  while (1 << power) < den do power = power + 1 end
  return meta(0x58, string.char(num, power, 24, 8))
end

-- Ticks per quarter note of a take's source.
local function take_ppq(take, item_start)
  local qn = reaper.TimeMap2_timeToQN(0, item_start)
  return math.floor(reaper.MIDI_GetPPQPosFromProjQN(take, qn + 1) - reaper.MIDI_GetPPQPosFromProjQN(take, qn) + 0.5)
end

-- The SMF message for a raw REAPER message, or nil when it has none (REAPER-only meta events).
local function smf_message(msg)
  local status = msg:byte(1)
  if status == 0xFF then
    local kind = msg:byte(2)
    if kind and kind >= 1 and kind <= 7 then return meta(kind, msg:sub(3)) end
    return nil
  elseif status == 0xF0 then
    return "\xF0" .. vlq(#msg - 1) .. msg:sub(2)
  elseif status >= 0x80 and status < 0xF0 then
    return msg
  end
end

-- Writes the active MIDI take of an item to a format-0 .mid file with the take's own resolution and
-- the project tempo and time signature at the item (tempo changes inside it follow), so the file
-- plays at the same speed in any program. Muted events are left out: a MIDI file cannot mute them.
handlers.export_midi_item = function(args)
  local take, item = S.midi_take(args)
  if type(args.path) ~= "string" or not args.path:lower():match("%.mid$") then
    error("path must be a .mid file path", 0)
  end
  if file_exists(args.path) and args.overwrite ~= true then
    error("the file exists: " .. args.path .. " (pass overwrite: true to replace it)", 0)
  end
  local start = reaper.GetMediaItemInfo_Value(item, "D_POSITION")
  local length = reaper.GetMediaItemInfo_Value(item, "D_LENGTH")
  local ppq = take_ppq(take, start)
  local ok, raw = reaper.MIDI_GetAllEvts(take, "")
  if not ok then error("REAPER could not read the MIDI events", 0) end

  local events, tick, pos, skipped_muted = {}, 0, 1, 0
  while pos <= #raw do
    local offset, flags, len, msg_pos = string.unpack("<i4Bi4", raw, pos)
    local msg = raw:sub(msg_pos, msg_pos + len - 1)
    pos = msg_pos + len
    tick = tick + offset
    if flags & 2 ~= 0 then
      skipped_muted = skipped_muted + 1
    else
      local bytes = smf_message(msg)
      if bytes then events[#events + 1] = { tick = tick, bytes = bytes, order = #events } end
    end
  end

  local t0 = reaper.MIDI_GetProjTimeFromPPQPos(take, 0)
  local num, den, bpm = reaper.TimeMap_GetTimeSigAtTime(0, t0)
  local head = { { tick = 0, bytes = tempo_meta(bpm), order = -3 }, { tick = 0, bytes = signature_meta(num, den), order = -2 } }
  local name = reaper.GetTakeName(take)
  if name and name ~= "" then head[#head + 1] = { tick = 0, bytes = meta(3, name), order = -1 } end
  local end_tick = math.max(tick, math.floor(reaper.MIDI_GetPPQPosFromProjTime(take, start + length) + 0.5))
  local tempo_changes = 0
  for i = 0, reaper.CountTempoTimeSigMarkers(0) - 1 do
    local _, time, _, _, marker_bpm, marker_num, marker_den = reaper.GetTempoTimeSigMarker(0, i)
    local marker_tick = math.floor(reaper.MIDI_GetPPQPosFromProjTime(take, time) + 0.5)
    if marker_tick > 0 and marker_tick < end_tick then
      head[#head + 1] = { tick = marker_tick, bytes = tempo_meta(marker_bpm), order = -3 }
      if marker_num and marker_num > 0 then
        head[#head + 1] = { tick = marker_tick, bytes = signature_meta(marker_num, marker_den), order = -2 }
      end
      tempo_changes = tempo_changes + 1
    end
  end
  for _, event in ipairs(events) do head[#head + 1] = event end
  table.sort(head, function(a, b)
    if a.tick ~= b.tick then return a.tick < b.tick end
    return a.order < b.order
  end)

  local body, last = {}, 0
  for _, event in ipairs(head) do
    body[#body + 1] = vlq(event.tick - last) .. event.bytes
    last = event.tick
  end
  body[#body + 1] = vlq(end_tick - last) .. "\xFF\x2F\x00"
  local track_data = table.concat(body)
  local file = io.open(args.path, "wb")
  if not file then error("cannot write " .. args.path, 0) end
  file:write("MThd", string.pack(">I4I2I2I2", 6, 0, 1, ppq), "MTrk", string.pack(">I4", #track_data), track_data)
  file:close()
  local _, notes = reaper.MIDI_CountEvts(take)
  return { path = args.path, ppq = ppq, notes = notes, events = #events, end_tick = end_tick,
    tempo = bpm, tempo_changes = tempo_changes, skipped_muted = skipped_muted }
end

-- Reads a Standard MIDI File into timed REAPER events. Tempo and time signature events do not become
-- events: they are returned separately (tempos, signatures) for import_tempo_map. Without that, the
-- notes keep their place in quarter notes, so they land on the same bars at the project tempo.
local function parse_smf(data)
  if data:sub(1, 4) ~= "MThd" then error("not a MIDI file (no MThd header)", 0) end
  local header_len = string.unpack(">I4", data, 5)
  local _, track_count, division = string.unpack(">I2I2I2", data, 9)
  if division & 0x8000 ~= 0 then error("MIDI files with SMPTE timing are not supported", 0) end
  local events, end_tick, pos = {}, 0, 9 + header_len
  local tempos, signatures = {}, {}
  while pos + 8 <= #data + 1 do
    local id, len = string.unpack(">c4I4", data, pos)
    local chunk_end = pos + 8 + len
    if id == "MTrk" then
      local p, tick, status = pos + 8, 0, nil
      while p < chunk_end do
        local delta
        delta, p = read_vlq(data, p)
        tick = tick + delta
        local byte = data:byte(p)
        if not byte then error("the MIDI file is truncated", 0) end
        if byte >= 0x80 then status, p = byte, p + 1 end
        if not status then error("the MIDI file starts an event without a status byte", 0) end
        if status == 0xFF then
          local kind = data:byte(p)
          local size
          size, p = read_vlq(data, p + 1)
          local payload = data:sub(p, p + size - 1)
          p = p + size
          status = nil
          if kind == 0x2F then
            end_tick = math.max(end_tick, tick)
          elseif kind == 0x51 and size == 3 then
            tempos[#tempos + 1] = { tick = tick, bpm = 60000000 / string.unpack(">I3", payload) }
          elseif kind == 0x58 and size >= 2 then
            signatures[#signatures + 1] = { tick = tick, num = payload:byte(1), den = 1 << payload:byte(2) }
          elseif kind >= 1 and kind <= 7 then
            events[#events + 1] = { tick = tick, msg = "\xFF" .. string.char(kind) .. payload }
          end
        elseif status == 0xF0 or status == 0xF7 then
          local size
          size, p = read_vlq(data, p)
          if status == 0xF0 then events[#events + 1] = { tick = tick, msg = "\xF0" .. data:sub(p, p + size - 1) } end
          p = p + size
          status = nil
        else
          local kind = status & 0xF0
          local size = (kind == 0xC0 or kind == 0xD0) and 1 or 2
          events[#events + 1] = { tick = tick, msg = string.char(status) .. data:sub(p, p + size - 1) }
          p = p + size
        end
      end
    end
    pos = chunk_end
  end
  for i, event in ipairs(events) do event.order = i end
  table.sort(events, function(a, b)
    if a.tick ~= b.tick then return a.tick < b.tick end
    return a.order < b.order
  end)
  local last = events[#events] and events[#events].tick or 0
  return events, math.max(end_tick, last), division, track_count, tempos, signatures
end

-- Replaces the project tempo map with the tempo and time signature events of a MIDI file whose tick 0
-- is at project time 0. Returns the number of markers written.
local function apply_file_tempo_map(tempos, signatures, division)
  local at = {}
  local ticks = {}
  local function slot(tick)
    if not at[tick] then at[tick] = { tick = tick }; ticks[#ticks + 1] = tick end
    return at[tick]
  end
  for _, t in ipairs(tempos) do slot(t.tick).bpm = t.bpm end
  for _, s in ipairs(signatures) do slot(s.tick).num, slot(s.tick).den = s.num, s.den end
  if #ticks == 0 then return 0 end
  table.sort(ticks)
  for i = reaper.CountTempoTimeSigMarkers(0) - 1, 0, -1 do reaper.DeleteTempoTimeSigMarker(0, i) end
  local bpm, seconds, previous = 120, 0, 0
  if at[0] == nil or at[0].bpm == nil then slot(0); table.sort(ticks) end
  for _, tick in ipairs(ticks) do
    local marker = at[tick]
    seconds = seconds + (tick - previous) / division * 60 / bpm
    bpm = marker.bpm or bpm
    if not reaper.SetTempoTimeSigMarker(0, -1, seconds, -1, -1, bpm, marker.num or 0, marker.den or 0, false) then
      error("REAPER refused the tempo marker at tick " .. tick, 0)
    end
    previous = tick
  end
  reaper.UpdateTimeline()
  return #ticks
end

-- Puts the notes and controllers of a .mid file on a track as one new MIDI item. Tick 0 of the file
-- sits at position_seconds, so a first note that is later in the file stays later; the item ends at
-- the file's end of track.
handlers.import_midi = function(args)
  local track = S.resolve_track(args.track)
  if type(args.path) ~= "string" or args.path == "" then error("path must be a non-empty string", 0) end
  if not file_exists(args.path) then error("MIDI file does not exist: " .. args.path, 0) end
  local position = args.position_seconds or 0
  if type(position) ~= "number" or position < 0 then error("position_seconds must be a number from 0", 0) end
  local file = assert(io.open(args.path, "rb"))
  local data = file:read("*a")
  file:close()
  local events, end_tick, division, _, tempos, signatures = parse_smf(data)
  if #events == 0 or end_tick == 0 then error("the MIDI file has no events", 0) end
  if args.import_tempo_map == true and position ~= 0 then
    error("import_tempo_map needs position_seconds 0: the file's tempo map starts at the project start", 0)
  end
  return undo("import MIDI", function()
    local tempo_markers
    if args.import_tempo_map == true then tempo_markers = apply_file_tempo_map(tempos, signatures, division) end
    local start_qn = reaper.TimeMap2_timeToQN(0, position)
    local end_time = reaper.TimeMap2_QNToTime(0, start_qn + end_tick / division)
    local item = reaper.CreateNewMIDIItemInProj(track, position, end_time, false)
    if not item then error("REAPER could not create the MIDI item", 0) end
    local take = reaper.GetActiveTake(item)
    local scale = take_ppq(take, position) / division
    local parts, last = {}, 0
    for _, event in ipairs(events) do
      local tick = math.floor(event.tick * scale + 0.5)
      parts[#parts + 1] = string.pack("<i4Bs4", tick - last, 0, event.msg)
      last = tick
    end
    if not reaper.MIDI_SetAllEvts(take, table.concat(parts)) then error("REAPER refused the MIDI events", 0) end
    reaper.MIDI_Sort(take)
    reaper.SetMediaItemInfo_Value(item, "D_LENGTH", end_time - position)
    reaper.UpdateItemInProject(item)
    local _, notes, ccs = reaper.MIDI_CountEvts(take)
    return { position = position, length = end_time - position, notes = notes, cc_events = ccs,
      source_ppq = division, end_tick = end_tick, tempo_markers = tempo_markers }
  end)
end
