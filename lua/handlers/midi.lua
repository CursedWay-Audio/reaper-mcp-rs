-- MIDI editing: change and delete notes, CC and other channel events, text and sysex events,
-- quantize. Times are project seconds; channels are 0-15, as in list_midi_notes.
-- Loaded by reaper_mcp_handlers.lua with the shared helpers and the handlers table.

local S, handlers = ...

local midi_take, require_int, resolve_track, undo = S.midi_take, S.require_int, S.resolve_track, S.undo

local function byte_range(value, field, low, high, prefix)
  if type(value) ~= "number" or value % 1 ~= 0 or value < low or value > high then
    error(prefix .. field .. " must be from " .. low .. " to " .. high, 0)
  end
  return math.floor(value)
end

local function note_count(take)
  local _, notes = reaper.MIDI_CountEvts(take)
  return notes
end

-- Changes notes by index; fields that are not given keep their value.
handlers.set_midi_notes = function(args)
  local take = midi_take(args)
  if type(args.notes) ~= "table" or #args.notes == 0 then error("notes must be a non-empty list", 0) end
  local count = note_count(take)
  for i, note in ipairs(args.notes) do
    local prefix = "note " .. i .. ": "
    if type(note.index) ~= "number" or note.index < 0 or note.index >= count or note.index % 1 ~= 0 then
      error(prefix .. "no note with index " .. tostring(note.index), 0)
    end
    if note.pitch ~= nil then byte_range(note.pitch, "pitch", 0, 127, prefix) end
    if note.velocity ~= nil then byte_range(note.velocity, "velocity", 1, 127, prefix) end
    if note.channel ~= nil then byte_range(note.channel, "channel", 0, 15, prefix) end
  end
  return undo("set MIDI notes", function()
    for _, note in ipairs(args.notes) do
      local start_ppq = note.start_seconds and reaper.MIDI_GetPPQPosFromProjTime(take, note.start_seconds) or nil
      local end_ppq = note.end_seconds and reaper.MIDI_GetPPQPosFromProjTime(take, note.end_seconds) or nil
      reaper.MIDI_SetNote(take, note.index, nil, note.muted, start_ppq, end_ppq, note.channel, note.pitch,
        note.velocity, true)
    end
    reaper.MIDI_Sort(take)
    return { changed = #args.notes, note_count = note_count(take) }
  end)
end

local function in_time(take, ppq, args)
  local time = reaper.MIDI_GetProjTimeFromPPQPos(take, ppq)
  if args.start_seconds ~= nil and time < args.start_seconds - 1e-9 then return false end
  if args.end_seconds ~= nil and time >= args.end_seconds - 1e-9 then return false end
  return true
end

-- Deletes notes by index, or every note that matches pitch and a time range; all = true deletes all.
handlers.delete_midi_notes = function(args)
  local take = midi_take(args)
  local filtered = args.pitch ~= nil or args.start_seconds ~= nil or args.end_seconds ~= nil
  if args.indexes == nil and not filtered and args.all ~= true then
    error("give indexes, a filter (pitch, start_seconds, end_seconds) or all", 0)
  end
  local wanted = {}
  if type(args.indexes) == "table" then
    for _, index in ipairs(args.indexes) do wanted[require_int(index, "indexes", 0)] = true end
  end
  return undo("delete MIDI notes", function()
    local deleted = 0
    for i = note_count(take) - 1, 0, -1 do
      local _, _, _, start_ppq, _, _, pitch = reaper.MIDI_GetNote(take, i)
      local hit
      if args.indexes ~= nil then
        hit = wanted[i] == true
      else
        hit = (args.pitch == nil or args.pitch == pitch) and in_time(take, start_ppq, args)
      end
      if hit and reaper.MIDI_DeleteNote(take, i) then deleted = deleted + 1 end
    end
    return { deleted = deleted, note_count = note_count(take) }
  end)
end

-- Channel events by status byte, and text and sysex events by type.
local CHANNEL_KINDS = { [0xB0] = "cc", [0xE0] = "pitch_bend", [0xC0] = "program", [0xD0] = "channel_pressure",
  [0xA0] = "aftertouch" }
local CHANNEL_STATUS = {}
for status, kind in pairs(CHANNEL_KINDS) do CHANNEL_STATUS[kind] = status end
local TEXT_KINDS = { [-1] = "sysex", [1] = "text", [2] = "copyright", [3] = "track_name", [4] = "instrument",
  [5] = "lyric", [6] = "marker", [7] = "cue" }
local TEXT_TYPE = {}
for kind_type, kind in pairs(TEXT_KINDS) do TEXT_TYPE[kind] = kind_type end
local CC_SHAPES = { [0] = "square", "linear", "slow", "fast_start", "fast_end", "bezier" }
local CC_SHAPE_VALUES = {}
for value, name in pairs(CC_SHAPES) do CC_SHAPE_VALUES[name] = value end

local function hex_bytes(text)
  local out = {}
  for byte in text:gmatch("%S+") do out[#out + 1] = string.format("%02X", byte:byte()) end
  return table.concat(out, " ")
end

local function describe_cc(take, i)
  local _, _, muted, ppq, status, channel, msg2, msg3 = reaper.MIDI_GetCC(take, i)
  local kind = CHANNEL_KINDS[status & 0xF0] or string.format("0x%02X", status)
  local event = { index = i, kind = kind, time_seconds = reaper.MIDI_GetProjTimeFromPPQPos(take, ppq),
    channel = channel, muted = muted }
  if kind == "cc" then
    event.controller, event.value = msg2, msg3
    local _, shape = reaper.MIDI_GetCCShape(take, i)
    event.shape = CC_SHAPES[shape]
  elseif kind == "pitch_bend" then
    event.value = ((msg3 << 7) | msg2) - 8192
  elseif kind == "program" then
    event.program = msg2
  elseif kind == "channel_pressure" then
    event.value = msg2
  elseif kind == "aftertouch" then
    event.pitch, event.value = msg2, msg3
  end
  return event
end

local function describe_text(take, i)
  local _, _, muted, ppq, kind_type, msg = reaper.MIDI_GetTextSysexEvt(take, i)
  local kind = TEXT_KINDS[kind_type] or ("type_" .. tostring(kind_type))
  local event = { index = i, kind = kind, time_seconds = reaper.MIDI_GetProjTimeFromPPQPos(take, ppq), muted = muted }
  if kind == "sysex" then
    local bytes = {}
    for b = 1, #msg do bytes[#bytes + 1] = string.format("%02X", msg:byte(b)) end
    event.data = table.concat(bytes, " ")
  else
    event.text = msg
  end
  return event
end

local function wanted_kinds(kinds)
  if type(kinds) ~= "table" or #kinds == 0 then return nil end
  local set = {}
  for _, kind in ipairs(kinds) do set[kind] = true end
  return set
end

handlers.list_midi_events = function(args)
  local take = midi_take(args)
  local kinds = wanted_kinds(args.kinds)
  local _, _, cc_count, text_count = reaper.MIDI_CountEvts(take)
  local events = {}
  for i = 0, cc_count - 1 do
    local event = describe_cc(take, i)
    if not kinds or kinds[event.kind] then events[#events + 1] = event end
  end
  for i = 0, text_count - 1 do
    local event = describe_text(take, i)
    if not kinds or kinds[event.kind] then events[#events + 1] = event end
  end
  table.sort(events, function(a, b) return a.time_seconds < b.time_seconds end)
  return { returned = #events, events = events }
end

local function sysex_bytes(data, prefix)
  if type(data) ~= "string" or not data:match("^%s*%x%x[%s%x]*$") then
    error(prefix .. 'data must be hex bytes like "7E 7F 09 01"', 0)
  end
  local bytes = {}
  for pair in data:gmatch("%x%x") do bytes[#bytes + 1] = string.char(tonumber(pair, 16)) end
  return table.concat(bytes)
end

-- The status byte and data bytes of a channel event, or nil for a text or sysex event.
local function channel_message(event, prefix)
  local kind = event.kind
  if kind == "cc" then
    return byte_range(event.controller, "controller", 0, 127, prefix), byte_range(event.value, "value", 0, 127, prefix)
  elseif kind == "pitch_bend" then
    local value = byte_range(event.value, "value", -8192, 8191, prefix) + 8192
    return value & 0x7F, value >> 7
  elseif kind == "program" then
    return byte_range(event.program, "program", 0, 127, prefix), 0
  elseif kind == "channel_pressure" then
    return byte_range(event.value, "value", 0, 127, prefix), 0
  elseif kind == "aftertouch" then
    return byte_range(event.pitch, "pitch", 0, 127, prefix), byte_range(event.value, "value", 0, 127, prefix)
  end
end

handlers.add_midi_events = function(args)
  local take = midi_take(args)
  if type(args.events) ~= "table" or #args.events == 0 then error("events must be a non-empty list", 0) end
  local prepared = {}
  for i, event in ipairs(args.events) do
    local prefix = "event " .. i .. ": "
    if type(event.time_seconds) ~= "number" then error(prefix .. "time_seconds must be a number", 0) end
    local entry = { ppq = reaper.MIDI_GetPPQPosFromProjTime(take, event.time_seconds) }
    if CHANNEL_STATUS[event.kind] then
      entry.status = CHANNEL_STATUS[event.kind]
      entry.channel = byte_range(event.channel or 0, "channel", 0, 15, prefix)
      entry.msg2, entry.msg3 = channel_message(event, prefix)
      if event.shape ~= nil then
        entry.shape = CC_SHAPE_VALUES[event.shape]
        if entry.shape == nil then error(prefix .. "shape must be square, linear, slow, fast_start, fast_end or bezier", 0) end
      end
    elseif event.kind == "sysex" then
      entry.text_type, entry.msg = -1, sysex_bytes(event.data, prefix)
    elseif TEXT_TYPE[event.kind] then
      if type(event.text) ~= "string" then error(prefix .. "text must be a string", 0) end
      entry.text_type, entry.msg = TEXT_TYPE[event.kind], event.text
    else
      error(prefix .. "kind must be cc, pitch_bend, program, channel_pressure, aftertouch, sysex, text, lyric, "
        .. "marker, cue, copyright, track_name or instrument", 0)
    end
    prepared[i] = entry
  end
  return undo("add MIDI events", function()
    for _, entry in ipairs(prepared) do
      if entry.status then
        reaper.MIDI_InsertCC(take, false, false, entry.ppq, entry.status, entry.channel, entry.msg2, entry.msg3)
        if entry.shape then
          -- REAPER keeps events in time order, so find the one just inserted.
          local _, _, cc_count = reaper.MIDI_CountEvts(take)
          for i = cc_count - 1, 0, -1 do
            local _, _, _, ppq, status, channel, msg2, msg3 = reaper.MIDI_GetCC(take, i)
            if math.abs(ppq - entry.ppq) < 0.5 and status == entry.status and channel == entry.channel
                and msg2 == entry.msg2 and msg3 == entry.msg3 then
              reaper.MIDI_SetCCShape(take, i, entry.shape, 0, true)
              break
            end
          end
        end
      else
        reaper.MIDI_InsertTextSysexEvt(take, false, false, entry.ppq, entry.text_type, entry.msg)
      end
    end
    reaper.MIDI_Sort(take)
    return { added = #prepared }
  end)
end

-- Deletes channel, text and sysex events of a kind (and controller) in a time range; all = true deletes all.
handlers.delete_midi_events = function(args)
  local take = midi_take(args)
  local filtered = args.kind ~= nil or args.controller ~= nil or args.start_seconds ~= nil or args.end_seconds ~= nil
  if not filtered and args.all ~= true then error("give a filter (kind, controller, start_seconds, end_seconds) or all", 0) end
  return undo("delete MIDI events", function()
    local deleted = 0
    local _, _, cc_count, text_count = reaper.MIDI_CountEvts(take)
    for i = cc_count - 1, 0, -1 do
      local event = describe_cc(take, i)
      local _, _, _, ppq = reaper.MIDI_GetCC(take, i)
      if (args.kind == nil or args.kind == event.kind)
          and (args.controller == nil or args.controller == event.controller)
          and in_time(take, ppq, args) and reaper.MIDI_DeleteCC(take, i) then
        deleted = deleted + 1
      end
    end
    if args.controller == nil then
      for i = text_count - 1, 0, -1 do
        local event = describe_text(take, i)
        local _, _, _, ppq = reaper.MIDI_GetTextSysexEvt(take, i)
        if (args.kind == nil or args.kind == event.kind) and in_time(take, ppq, args)
            and reaper.MIDI_DeleteTextSysexEvt(take, i) then
          deleted = deleted + 1
        end
      end
    end
    return { deleted = deleted }
  end)
end

-- The track's MIDI note map (pitches 0-127): names an instrument exposes or a note name file
-- loads. channel -1 is the all-channel (omni) name, 0-15 is one channel; a channel entry equal
-- to the omni name is omitted.
handlers.discover_drum_map = function(args)
  local track, index = resolve_track(args.track)
  local notes = {}
  for pitch = 0, 127 do
    local all = reaper.GetTrackMIDINoteNameEx(0, track, pitch, -1)
    if all and all ~= "" then
      notes[#notes + 1] = { pitch = pitch, name = all, channel = -1 }
    end
    for channel = 0, 15 do
      local name = reaper.GetTrackMIDINoteNameEx(0, track, pitch, channel)
      if name and name ~= "" and name ~= all then
        notes[#notes + 1] = { pitch = pitch, name = name, channel = channel }
      end
    end
  end
  return { track = index, count = #notes, notes = notes }
end

local GRID_QN = { ["1/1"] = 4, ["1/2"] = 2, ["1/4"] = 1, ["1/8"] = 0.5, ["1/16"] = 0.25, ["1/32"] = 0.125,
  ["1/64"] = 0.0625, ["1/4T"] = 2 / 3, ["1/8T"] = 1 / 3, ["1/16T"] = 1 / 6 }

-- Moves note starts toward the nearest grid line by strength percent; the length is kept
-- unless ends = true quantizes the ends too.
handlers.quantize_midi = function(args)
  local take = midi_take(args)
  local grid = args.grid or "grid"
  local step = GRID_QN[grid]
  if grid == "grid" then
    local _, division = reaper.GetSetProjectGrid(0, false)
    step = division * 4
  end
  if not step then error("grid must be grid, 1/1, 1/2, 1/4, 1/8, 1/16, 1/32, 1/64, 1/4T, 1/8T or 1/16T", 0) end
  local strength = (args.strength or 100) / 100
  if type(strength) ~= "number" or strength < 0 or strength > 1 then error("strength must be from 0 to 100", 0) end
  local function snap(ppq)
    local qn = reaper.MIDI_GetProjQNFromPPQPos(take, ppq)
    local target = math.floor(qn / step + 0.5) * step
    return reaper.MIDI_GetPPQPosFromProjQN(take, qn + (target - qn) * strength)
  end
  return undo("quantize MIDI", function()
    local count = note_count(take)
    for i = 0, count - 1 do
      local _, _, _, start_ppq, end_ppq, _, pitch = reaper.MIDI_GetNote(take, i)
      if args.pitch == nil or args.pitch == pitch then
        local new_start = snap(start_ppq)
        local new_end = args.ends == true and snap(end_ppq) or end_ppq + (new_start - start_ppq)
        if new_end <= new_start then new_end = end_ppq end
        reaper.MIDI_SetNote(take, i, nil, nil, new_start, new_end, nil, nil, nil, true)
      end
    end
    reaper.MIDI_Sort(take)
    return { quantized = count, grid = grid, strength = strength * 100 }
  end)
end

-- A seeded random number generator (64-bit LCG), the same in every Lua 5.4 so that a seed always
-- gives the same result. Returns a function giving numbers from -1 to 1.
local function random_from(seed)
  local state = math.floor(seed)
  return function()
    state = state * 6364136223846793005 + 1442695040888963407
    return ((state >> 11) / (1 << 53)) * 2 - 1
  end
end

-- Moves note starts by up to ±timing_ms, scales lengths by up to ±length_percent and changes
-- velocities by up to ±velocity, for notes of `pitch` starting from start_seconds to end_seconds.
handlers.humanize_midi = function(args)
  local take, item = midi_take(args)
  local timing = (args.timing_ms or 0) / 1000
  local length = (args.length_percent or 0) / 100
  local velocity = args.velocity or 0
  if timing == 0 and length == 0 and velocity == 0 then error("give timing_ms, length_percent or velocity", 0) end
  if timing < 0 or timing > 1 then error("timing_ms must be from 0 to 1000", 0) end
  if length < 0 or length >= 1 then error("length_percent must be from 0 to 99", 0) end
  if velocity < 0 or velocity > 127 then error("velocity must be from 0 to 127", 0) end
  local seed = args.seed and require_int(args.seed, "seed", 0) or (os.time() % 1000000)
  local random = random_from(seed)
  local item_start = reaper.GetMediaItemInfo_Value(item, "D_POSITION")
  return undo("humanize MIDI", function()
    local changed = 0
    for i = 0, note_count(take) - 1 do
      local _, _, _, start_ppq, end_ppq, _, pitch, vel = reaper.MIDI_GetNote(take, i)
      local start = reaper.MIDI_GetProjTimeFromPPQPos(take, start_ppq)
      local stop = reaper.MIDI_GetProjTimeFromPPQPos(take, end_ppq)
      if (args.pitch == nil or args.pitch == pitch)
        and (args.start_seconds == nil or start >= args.start_seconds)
        and (args.end_seconds == nil or start < args.end_seconds) then
        -- Three draws per note whatever is asked, so the same seed moves a note the same way.
        local dt, dl, dv = random() * timing, random() * length, random() * velocity
        local new_start = math.max(item_start, start + dt)
        local new_stop = new_start + (stop - start) * (1 + dl)
        local start_out = reaper.MIDI_GetPPQPosFromProjTime(take, new_start)
        local end_out = math.max(start_out + 1, reaper.MIDI_GetPPQPosFromProjTime(take, new_stop))
        local vel_out = math.max(1, math.min(127, math.floor(vel + dv + 0.5)))
        reaper.MIDI_SetNote(take, i, nil, nil, start_out, end_out, nil, nil, vel_out, true)
        changed = changed + 1
      end
    end
    reaper.MIDI_Sort(take)
    return { humanized = changed, seed = seed, timing_ms = timing * 1000, length_percent = length * 100,
      velocity = velocity }
  end)
end

handlers.transpose_midi = function(args)
  local take = midi_take(args)
  local semitones = require_int(args.semitones, "semitones", -127)
  if semitones > 127 then error("semitones must be from -127 to 127", 0) end
  local count, pitches = note_count(take), {}
  for i = 0, count - 1 do
    local _, _, _, _, _, _, pitch = reaper.MIDI_GetNote(take, i)
    local shifted = pitch + semitones
    if shifted < 0 or shifted > 127 then error("transposed pitch would be outside 0-127", 0) end
    pitches[i] = shifted
  end
  return undo("transpose MIDI", function()
    for i = 0, count - 1 do reaper.MIDI_SetNote(take, i, nil, nil, nil, nil, nil, pitches[i], nil, true) end
    reaper.MIDI_Sort(take)
    return { transposed = count, semitones = semitones }
  end)
end

local SCALE_STEPS = {
  major = { 0, 2, 4, 5, 7, 9, 11 },
  minor = { 0, 2, 3, 5, 7, 8, 10 },
}

-- Pure pitch mapping: nearest MIDI pitch with a scale pitch class; ties choose lower pitch.
local function scale_pitch(pitch, root, steps)
  local best, distance
  for candidate = 0, 127 do
    local step = (candidate - root) % 12
    local in_scale = false
    for _, allowed in ipairs(steps) do
      if step == allowed then in_scale = true; break end
    end
    local delta = math.abs(candidate - pitch)
    if in_scale and (distance == nil or delta < distance or (delta == distance and candidate < best)) then
      best, distance = candidate, delta
    end
  end
  return best
end

handlers.snap_midi_to_scale = function(args)
  local take = midi_take(args)
  local root = byte_range(args.root, "root", 0, 11, "")
  local steps = SCALE_STEPS[args.scale]
  if not steps then error("scale must be major or minor", 0) end
  local count, pitches = note_count(take), {}
  for i = 0, count - 1 do
    local _, _, _, _, _, _, pitch = reaper.MIDI_GetNote(take, i)
    pitches[i] = scale_pitch(pitch, root, steps)
  end
  return undo("snap MIDI to scale", function()
    for i = 0, count - 1 do reaper.MIDI_SetNote(take, i, nil, nil, nil, nil, nil, pitches[i], nil, true) end
    reaper.MIDI_Sort(take)
    return { snapped = count, root = root, scale = args.scale }
  end)
end

-- Return the legato end for a note. Notes without a later onset keep their existing end.
local function legato_end(start_ppq, end_ppq, next_start_ppq)
  if next_start_ppq and next_start_ppq > start_ppq then return next_start_ppq end
  return end_ppq
end

local function clamp_velocity(value)
  return math.max(1, math.min(127, math.floor(value + 0.5)))
end

-- Planners are pure: they take notes (0-based, start_ppq/end_ppq/pitch/vel) and return a table of
-- new { end_ppq, vel } by index, holding only the fields that change.
local function plan_legato(notes, count)
  local plan = {}
  for i = 0, count - 1 do
    local next_start_ppq
    for j = i + 1, count - 1 do
      if notes[j].start_ppq > notes[i].start_ppq then
        next_start_ppq = notes[j].start_ppq
        break
      end
    end
    local end_ppq = legato_end(notes[i].start_ppq, notes[i].end_ppq, next_start_ppq)
    if end_ppq ~= notes[i].end_ppq then plan[i] = { end_ppq = end_ppq } end
  end
  return plan
end

local function plan_scale_velocity(notes, count, percent)
  local plan = {}
  for i = 0, count - 1 do
    local vel = clamp_velocity(notes[i].vel * percent / 100)
    if vel ~= notes[i].vel then plan[i] = { vel = vel } end
  end
  return plan
end

-- Velocity follows the note start linearly from the first onset (from_velocity) to the last one
-- (to_velocity); when every note starts together they all get from_velocity.
local function plan_ramp_velocity(notes, count, from_velocity, to_velocity)
  local first, last
  for i = 0, count - 1 do
    first = math.min(first or notes[i].start_ppq, notes[i].start_ppq)
    last = math.max(last or notes[i].start_ppq, notes[i].start_ppq)
  end
  local plan = {}
  for i = 0, count - 1 do
    local at = last > first and (notes[i].start_ppq - first) / (last - first) or 0
    local vel = clamp_velocity(from_velocity + (to_velocity - from_velocity) * at)
    if vel ~= notes[i].vel then plan[i] = { vel = vel } end
  end
  return plan
end

-- A note that is still sounding when the next note of the same pitch starts ends at that onset.
local function plan_remove_overlaps(notes, count)
  local plan = {}
  for i = 0, count - 1 do
    local next_start_ppq
    for j = 0, count - 1 do
      local later = notes[j].start_ppq
      if notes[j].pitch == notes[i].pitch and later > notes[i].start_ppq
        and (next_start_ppq == nil or later < next_start_ppq) then
        next_start_ppq = later
      end
    end
    if next_start_ppq and next_start_ppq < notes[i].end_ppq then plan[i] = { end_ppq = next_start_ppq } end
  end
  return plan
end

local function velocity_arg(value, field)
  if type(value) ~= "number" or value % 1 ~= 0 or value < 1 or value > 127 then
    error(field .. " must be a velocity from 1 to 127", 0)
  end
  return value
end

handlers.edit_midi = function(args)
  local take = midi_take(args)
  local operation = args.operation
  local plan_for
  if operation == "legato" then
    plan_for = plan_legato
  elseif operation == "scale_velocity" then
    local percent = args.percent
    if type(percent) ~= "number" or percent <= 0 or percent > 1000 then
      error("percent must be greater than 0 and at most 1000", 0)
    end
    plan_for = function(notes, count) return plan_scale_velocity(notes, count, percent) end
  elseif operation == "ramp_velocity" then
    local from_velocity = velocity_arg(args.from_velocity, "from_velocity")
    local to_velocity = velocity_arg(args.to_velocity, "to_velocity")
    plan_for = function(notes, count) return plan_ramp_velocity(notes, count, from_velocity, to_velocity) end
  elseif operation == "remove_overlaps" then
    plan_for = plan_remove_overlaps
  else
    error("operation must be legato, scale_velocity, ramp_velocity or remove_overlaps", 0)
  end
  local count, notes = note_count(take), {}
  for i = 0, count - 1 do
    local _, _, _, start_ppq, end_ppq, _, pitch, vel = reaper.MIDI_GetNote(take, i)
    notes[i] = { start_ppq = start_ppq, end_ppq = end_ppq, pitch = pitch, vel = vel }
  end
  local plan, changed = plan_for(notes, count), 0
  for _ in pairs(plan) do changed = changed + 1 end
  return undo(operation .. " MIDI", function()
    for i = 0, count - 1 do
      if plan[i] then
        reaper.MIDI_SetNote(take, i, nil, nil, nil, plan[i].end_ppq, nil, nil, plan[i].vel, true)
      end
    end
    reaper.MIDI_Sort(take)
    return { edited = changed, operation = operation }
  end)
end
