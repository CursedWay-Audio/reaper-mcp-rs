-- FX containers, parameter modulation (LFO, audio control signal) and parameter links, through
-- REAPER 7's named FX configuration values.
-- Loaded by reaper_mcp_handlers.lua with the shared helpers and the handlers table.

local S, handlers = ...

local find_param, fx_call, fx_name, require_int, resolve_chain, resolve_fx, resolve_track, undo = S.find_param, S.fx_call, S.fx_name, S.require_int, S.resolve_chain, S.resolve_fx, S.resolve_track, S.undo

local function named(track, fx, key)
  local ok, value = fx_call(track, "GetNamedConfigParm", fx, key)
  if not ok then return nil end
  return value
end

local function container_count(track, fx)
  return tonumber(named(track, fx, "container_count") or "")
end

-- An FX with its address and, for a container, the FX inside it (addresses from container_item.X).
local function describe_node(track, address)
  local count = container_count(track, address)
  local node = { address = address, name = fx_name(track, address), enabled = reaper.TrackFX_GetEnabled(track, address),
    offline = reaper.TrackFX_GetOffline(track, address),
    is_container = count ~= nil }
  if count then
    local children = {}
    for i = 0, count - 1 do
      local child = tonumber(named(track, address, "container_item." .. i) or "")
      if child then children[#children + 1] = describe_node(track, child) end
    end
    node.children = children
  end
  return node
end

handlers.list_fx_tree = function(args)
  local track, index = resolve_track(args.track)
  local fx = {}
  for i = 0, reaper.TrackFX_GetCount(track) - 1 do fx[#fx + 1] = describe_node(track, i) end
  return { track = index, fx = fx }
end

-- The path to an FX: the 0-based position at each level from the top, with the address and FX
-- count of every container on the way. nil when the address is not on the track.
local function path_of(track, address)
  local function search(nodes, count, trail)
    for i, child in ipairs(nodes) do
      local step = { position = i - 1, address = child, count = count }
      trail[#trail + 1] = step
      if child == address then return trail end
      local inside = container_count(track, child)
      if inside then
        local children = {}
        for j = 0, inside - 1 do children[#children + 1] = tonumber(named(track, child, "container_item." .. j) or "") end
        if search(children, inside, trail) then return trail end
      end
      trail[#trail] = nil
    end
  end
  local top, count = {}, reaper.TrackFX_GetCount(track)
  for i = 0, count - 1 do top[#top + 1] = i end
  return search(top, count, {})
end

-- The address of `position` inside a container, a place REAPER can move an FX to:
-- 0x2000000 + i1 + (n1 + 1) * (i2 + (n2 + 1) * (...)) with 1-based positions i and the FX counts n
-- of the chains they are in.
local function address_in(track, container, position)
  local path = path_of(track, container)
  local address, scale = 0, 1
  for _, step in ipairs(path) do
    address = address + (step.position + 1) * scale
    scale = scale * (step.count + 1)
  end
  return 0x2000000 + address + (position + 1) * scale
end

-- Moves an FX (a top-level index or an address) into a container at any depth, at `position`
-- inside it (default: the end). Returns the tree.
local function move_into(track, fx, container, position)
  local inside = container_count(track, container)
  if not inside then error("fx " .. container .. " is not a container", 0) end
  if fx == container then error("an FX cannot be moved into itself", 0) end
  for _, step in ipairs(path_of(track, container)) do
    if step.address == fx then error("a container cannot be moved inside itself", 0) end
  end
  position = position and math.min(require_int(position, "position", 0), inside) or inside
  reaper.TrackFX_CopyToTrack(track, fx, track, address_in(track, container, position), true)
end

-- The address of the FX at the given 0-based positions, from the top level down.
local function address_at(track, positions)
  local address = positions[1]
  for depth = 2, #positions do
    address = tonumber(named(track, address, "container_item." .. positions[depth]))
  end
  return address
end

handlers.create_fx_container = function(args)
  local track = resolve_track(args.track)
  -- Addresses inside containers change with the top-level count, so the parent is kept by its
  -- positions; the new container is added last at the top level, which leaves them as they are.
  local positions
  if args.container ~= nil then
    local parent = resolve_fx(track, args.container, "container")
    if not container_count(track, parent) then error("fx " .. parent .. " is not a container", 0) end
    positions = {}
    for _, step in ipairs(path_of(track, parent)) do positions[#positions + 1] = step.position end
  end
  return undo("create FX container", function()
    local index = reaper.TrackFX_AddByName(track, "Container", false, -1)
    if index < 0 then error("REAPER could not create a container (REAPER 7 or later is needed)", 0) end
    if type(args.name) == "string" and args.name ~= "" then
      reaper.TrackFX_SetNamedConfigParm(track, index, "renamed_name", args.name)
    end
    if not positions then return describe_node(track, index) end
    local parent = address_at(track, positions)
    move_into(track, index, parent, container_count(track, parent))
    parent = address_at(track, positions)
    local count = container_count(track, parent)
    return describe_node(track, tonumber(named(track, parent, "container_item." .. (count - 1))))
  end)
end

handlers.move_fx_to_container = function(args)
  local track = resolve_track(args.track)
  local fx = resolve_fx(track, args.fx)
  local container = resolve_fx(track, args.container, "container")
  return undo("move FX to container", function()
    move_into(track, fx, container, args.position)
    return handlers.list_fx_tree({ track = args.track })
  end)
end

-- Moves an FX from inside a container to the top level of the chain, at `position` (default: the
-- end). Returns the tree.
handlers.move_fx_out_of_container = function(args)
  local track = resolve_track(args.track)
  local fx = resolve_fx(track, args.fx)
  if fx < 0x2000000 then error("fx " .. fx .. " is not inside a container", 0) end
  local count = reaper.TrackFX_GetCount(track)
  local position = args.position and math.min(require_int(args.position, "position", 0), count) or count
  return undo("move FX out of container", function()
    reaper.TrackFX_CopyToTrack(track, fx, track, position, true)
    return handlers.list_fx_tree({ track = args.track })
  end)
end

-- Parameter modulation ------------------------------------------------------------------------
local LFO_SHAPES = { [0] = "sine", "square", "saw_left", "saw_right", "triangle", "random" }
local LFO_FIELDS = { speed = "speed", strength = "strength", phase = "phase", direction = "dir" }
local ACS_FIELDS = { attack = "attack", release = "release", strength = "strength", min_db = "dblo",
  max_db = "dbhi", channel = "chan", direction = "dir" }

local function number_of(track, fx, key)
  return tonumber(named(track, fx, key) or "") or 0
end

local function describe_modulation(track, fx, param)
  local base = "param." .. param .. "."
  local lfo = { active = number_of(track, fx, base .. "lfo.active") ~= 0,
    shape = LFO_SHAPES[math.floor(number_of(track, fx, base .. "lfo.shape"))],
    tempo_sync = number_of(track, fx, base .. "lfo.temposync") ~= 0 }
  for key, field in pairs(LFO_FIELDS) do lfo[key] = number_of(track, fx, base .. "lfo." .. field) end
  local acs = { active = number_of(track, fx, base .. "acs.active") ~= 0,
    stereo = number_of(track, fx, base .. "acs.stereo") ~= 0 }
  for key, field in pairs(ACS_FIELDS) do acs[key] = number_of(track, fx, base .. "acs." .. field) end
  local link = { active = number_of(track, fx, base .. "plink.active") ~= 0,
    source_fx = math.floor(number_of(track, fx, base .. "plink.effect")),
    source_param = math.floor(number_of(track, fx, base .. "plink.param")),
    scale = number_of(track, fx, base .. "plink.scale"), offset = number_of(track, fx, base .. "plink.offset") }
  return { fx = fx, param = param, active = number_of(track, fx, base .. "mod.active") ~= 0,
    baseline = number_of(track, fx, base .. "mod.baseline"), lfo = lfo, acs = acs, link = link }
end

-- The FX parameter the arguments name, on a track's chain or (with `item`) a take's.
local function target(args)
  local chain = resolve_chain(args)
  local fx = resolve_fx(chain, args.fx)
  return chain, fx, find_param(chain, fx, args.param)
end

handlers.get_param_modulation = function(args)
  return describe_modulation(target(args))
end

local function set_named(track, fx, key, value)
  if type(value) == "boolean" then value = value and 1 or 0 end
  if not fx_call(track, "SetNamedConfigParm", fx, key, tostring(value)) then
    error("REAPER refused " .. key .. " (parameter modulation needs REAPER 6.37 or later)", 0)
  end
end

handlers.set_param_modulation = function(args)
  local track, fx, param = target(args)
  local base = "param." .. param .. "."
  local lfo_shape
  if type(args.lfo) == "table" and args.lfo.shape ~= nil then
    for value, name in pairs(LFO_SHAPES) do if name == args.lfo.shape then lfo_shape = value end end
    if lfo_shape == nil then error("lfo shape must be sine, square, saw_left, saw_right, triangle or random", 0) end
  end
  return undo("set parameter modulation", function()
    local turning_on = (type(args.lfo) == "table" and args.lfo.active) or (type(args.acs) == "table" and args.acs.active)
    if args.active ~= nil then set_named(track, fx, base .. "mod.active", args.active)
    elseif turning_on then set_named(track, fx, base .. "mod.active", true) end
    if args.baseline ~= nil then set_named(track, fx, base .. "mod.baseline", args.baseline) end
    if type(args.lfo) == "table" then
      if args.lfo.active ~= nil then set_named(track, fx, base .. "lfo.active", args.lfo.active) end
      if lfo_shape ~= nil then set_named(track, fx, base .. "lfo.shape", lfo_shape) end
      if args.lfo.tempo_sync ~= nil then set_named(track, fx, base .. "lfo.temposync", args.lfo.tempo_sync) end
      for key, field in pairs(LFO_FIELDS) do
        if args.lfo[key] ~= nil then set_named(track, fx, base .. "lfo." .. field, args.lfo[key]) end
      end
    end
    if type(args.acs) == "table" then
      if args.acs.active ~= nil then set_named(track, fx, base .. "acs.active", args.acs.active) end
      if args.acs.stereo ~= nil then set_named(track, fx, base .. "acs.stereo", args.acs.stereo) end
      for key, field in pairs(ACS_FIELDS) do
        if args.acs[key] ~= nil then set_named(track, fx, base .. "acs." .. field, args.acs[key]) end
      end
    end
    return describe_modulation(track, fx, param)
  end)
end

-- Links a parameter to another FX parameter on the same track (REAPER's parameter link).
handlers.set_param_link = function(args)
  local track, fx, param = target(args)
  local base = "param." .. param .. "."
  local source_fx, source_param
  if args.active ~= false then
    source_fx = resolve_fx(track, args.source_fx, "source_fx")
    source_param = find_param(track, source_fx, args.source_param)
  end
  return undo("set parameter link", function()
    if args.active == false then
      set_named(track, fx, base .. "plink.active", false)
    else
      set_named(track, fx, base .. "mod.active", true)
      set_named(track, fx, base .. "plink.active", true)
      set_named(track, fx, base .. "plink.effect", source_fx)
      set_named(track, fx, base .. "plink.param", source_param)
      if args.scale ~= nil then set_named(track, fx, base .. "plink.scale", args.scale) end
      if args.offset ~= nil then set_named(track, fx, base .. "plink.offset", args.offset) end
    end
    return describe_modulation(track, fx, param)
  end)
end
