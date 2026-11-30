-- Hardware outputs of a track (send category 1) and the audio outputs of the machine.
-- Loaded by reaper_mcp_handlers.lua with the shared helpers and the handlers table.

local S, handlers = ...

local db_to_gain, gain_to_db, require_int, resolve_track, undo = S.db_to_gain, S.gain_to_db, S.require_int, S.resolve_track, S.undo

local HW = 1

local function describe_output(track, i)
  local destination = math.floor(reaper.GetTrackSendInfo_Value(track, HW, i, "I_DSTCHAN"))
  local channel = destination & 1023
  local volume = reaper.GetTrackSendInfo_Value(track, HW, i, "D_VOL")
  return {
    index = i,
    -- 1-based first output channel, as REAPER's routing window shows it.
    output_channel = channel + 1,
    output_name = reaper.GetOutputChannelName(channel),
    mono = destination & 1024 ~= 0,
    source_channel = reaper.GetTrackSendInfo_Value(track, HW, i, "I_SRCCHAN"),
    volume_db = gain_to_db(volume),
    pan = reaper.GetTrackSendInfo_Value(track, HW, i, "D_PAN"),
    mute = reaper.GetTrackSendInfo_Value(track, HW, i, "B_MUTE") ~= 0,
    mode = reaper.GetTrackSendInfo_Value(track, HW, i, "I_SENDMODE"),
  }
end

local function list_outputs(track)
  local outputs = {}
  for i = 0, reaper.GetTrackNumSends(track, HW) - 1 do outputs[#outputs + 1] = describe_output(track, i) end
  return outputs
end

local function apply_output(track, i, args)
  if args.output_channel ~= nil or args.mono ~= nil then
    local current = math.floor(reaper.GetTrackSendInfo_Value(track, HW, i, "I_DSTCHAN"))
    local channel = current & 1023
    if args.output_channel ~= nil then channel = require_int(args.output_channel, "output_channel", 1) - 1 end
    local mono = current & 1024 ~= 0
    if args.mono ~= nil then mono = args.mono == true end
    reaper.SetTrackSendInfo_Value(track, HW, i, "I_DSTCHAN", channel | (mono and 1024 or 0))
  end
  if args.source_channel ~= nil then
    reaper.SetTrackSendInfo_Value(track, HW, i, "I_SRCCHAN", require_int(args.source_channel, "source_channel", -1))
  end
  if args.volume_db ~= nil then reaper.SetTrackSendInfo_Value(track, HW, i, "D_VOL", db_to_gain(args.volume_db)) end
  if args.pan ~= nil then reaper.SetTrackSendInfo_Value(track, HW, i, "D_PAN", math.max(-1, math.min(1, args.pan))) end
  if args.mute ~= nil then reaper.SetTrackSendInfo_Value(track, HW, i, "B_MUTE", args.mute and 1 or 0) end
  if args.mode ~= nil then
    if args.mode ~= 0 and args.mode ~= 1 and args.mode ~= 3 then error("mode must be 0 (post-fader), 1 (pre-FX) or 3 (post-FX)", 0) end
    reaper.SetTrackSendInfo_Value(track, HW, i, "I_SENDMODE", args.mode)
  end
end

local function output_index(track, index)
  local i = require_int(index, "index", 0)
  if i >= reaper.GetTrackNumSends(track, HW) then error("hardware output index is out of range", 0) end
  return i
end

handlers.list_hardware_outputs = function(args)
  return list_outputs(resolve_track(args.track))
end

handlers.create_hardware_output = function(args)
  local track = resolve_track(args.track)
  if args.output_channel ~= nil then require_int(args.output_channel, "output_channel", 1) end
  return undo("create hardware output", function()
    local i = reaper.CreateTrackSend(track, nil)
    if i < 0 then error("REAPER could not create the hardware output", 0) end
    apply_output(track, i, args)
    return describe_output(track, i)
  end)
end

handlers.set_hardware_output = function(args)
  local track = resolve_track(args.track)
  local i = output_index(track, args.index)
  return undo("set hardware output", function()
    apply_output(track, i, args)
    return describe_output(track, i)
  end)
end

handlers.remove_hardware_output = function(args)
  local track = resolve_track(args.track)
  local i = output_index(track, args.index)
  return undo("remove hardware output", function()
    if not reaper.RemoveTrackSend(track, HW, i) then error("REAPER could not remove the hardware output", 0) end
    return list_outputs(track)
  end)
end

-- The audio outputs of the machine, for output_channel.
handlers.list_outputs = function()
  local outputs = {}
  for i = 0, reaper.GetNumAudioOutputs() - 1 do
    outputs[#outputs + 1] = { channel = i + 1, name = reaper.GetOutputChannelName(i) }
  end
  return outputs
end
