-- FX, parameter, pin and FX-chain handlers.
-- Loaded by reaper_mcp_handlers.lua with the shared helpers and the handlers table.

local S, handlers = ...

local file_exists, find_param, fx_call, fx_envelope, fx_name, require_int, resolve_chain, resolve_fx, resolve_track, undo = S.file_exists, S.find_param, S.fx_call, S.fx_envelope, S.fx_name, S.require_int, S.resolve_chain, S.resolve_fx, S.resolve_track, S.undo

local function describe_param(chain, fx, i)
  local _, name = fx_call(chain, "GetParamName", fx, i, "")
  local _, formatted = fx_call(chain, "GetFormattedParamValue", fx, i, "")
  local _, minimum, maximum = fx_call(chain, "GetParam", fx, i)
  return {
    index = i,
    name = name,
    normalized = fx_call(chain, "GetParamNormalized", fx, i),
    formatted = formatted,
    min = minimum,
    max = maximum,
  }
end

handlers.list_fx = function(args)
  local chain = resolve_chain(args)
  local fx = {}
  for i = 0, fx_call(chain, "GetCount") - 1 do
    fx[#fx + 1] = {
      index = i,
      name = fx_name(chain, i),
      enabled = fx_call(chain, "GetEnabled", i),
      offline = fx_call(chain, "GetOffline", i),
      param_count = fx_call(chain, "GetNumParams", i),
    }
  end
  return fx
end

-- Installed plugin names close to a name that add_fx could not load. "VST3: MCM EQ (MCM Audio)" is
-- compared by its core "mceq" (type prefix and vendor dropped, letters and digits only).
local function plugin_core(name)
  local core = name:gsub("^%a[%w]*:%s*", ""):gsub("%s*%([^()]*%)%s*$", "")
  return (core:lower():gsub("[^%w]", ""))
end

local function edit_distance(a, b)
  local previous = {}
  for j = 0, #b do previous[j] = j end
  for i = 1, #a do
    local row = { [0] = i }
    for j = 1, #b do
      local cost = a:byte(i) == b:byte(j) and 0 or 1
      row[j] = math.min(previous[j] + 1, row[j - 1] + 1, previous[j - 1] + cost)
    end
    previous = row
  end
  return previous[#b]
end

-- Returns up to five installed names, best first, and the installed name that matches the asked one
-- exactly (so a plugin that is installed but failed to load can be told from one that is missing).
local function similar_installed_plugins(asked)
  local want = plugin_core(asked)
  local scored, exact = {}, nil
  local i = 0
  while true do
    local ok, name = reaper.EnumInstalledFX(i)
    if not ok then break end
    i = i + 1
    local core = plugin_core(name)
    local score
    if core == want or name:lower() == asked:lower() then
      score = 0
      exact = exact or name
    elseif want ~= "" and (core:find(want, 1, true) or want:find(core, 1, true)) then
      score = 1
    else
      local distance = edit_distance(core, want)
      if distance <= math.max(2, #want // 4) then score = 2 + distance end
    end
    if score then scored[#scored + 1] = { name = name, score = score } end
  end
  table.sort(scored, function(a, b)
    if a.score ~= b.score then return a.score < b.score end
    return a.name < b.name
  end)
  local names = {}
  for n = 1, math.min(5, #scored) do names[n] = scored[n].name end
  return names, exact
end

handlers.add_fx = function(args)
  local chain = resolve_chain(args)
  if type(args.name) ~= "string" or args.name == "" then error("name must be a non-empty string") end
  return undo("add FX", function()
    -- TakeFX_AddByName has no record-input-FX flag: (take, name, instantiate).
    local index
    if chain.take then
      index = fx_call(chain, "AddByName", args.name, -1)
    else
      index = fx_call(chain, "AddByName", args.name, false, -1)
    end
    if index < 0 then
      local names, exact = similar_installed_plugins(args.name)
      local message = "FX not found or could not be loaded: " .. args.name
      if exact then
        message = message .. ". It is installed as " .. exact .. " but REAPER failed to load it (missing license, broken file or wrong bit depth?)"
      elseif #names > 0 then
        message = message .. ". Closest installed names (use one exactly): " .. table.concat(names, "; ")
      end
      error(message, 0)
    end
    return { index = index, name = fx_name(chain, index), param_count = fx_call(chain, "GetNumParams", index) }
  end)
end

handlers.remove_fx = function(args)
  local chain = resolve_chain(args)
  local fx = resolve_fx(chain, args.fx)
  return undo("remove FX", function()
    local name = fx_name(chain, fx)
    if not fx_call(chain, "Delete", fx) then error("REAPER refused to delete the FX") end
    return { removed = name }
  end)
end

handlers.set_fx_enabled = function(args)
  local chain = resolve_chain(args)
  local fx = resolve_fx(chain, args.fx)
  if args.enabled == nil and args.offline == nil then error("give enabled, offline or both", 0) end
  for _, field in ipairs({ "enabled", "offline" }) do
    if args[field] ~= nil and type(args[field]) ~= "boolean" then error(field .. " must be a boolean") end
  end
  return undo("enable FX", function()
    if args.offline ~= nil then fx_call(chain, "SetOffline", fx, args.offline) end
    if args.enabled ~= nil then fx_call(chain, "SetEnabled", fx, args.enabled) end
    return { index = fx, name = fx_name(chain, fx), enabled = fx_call(chain, "GetEnabled", fx),
      offline = fx_call(chain, "GetOffline", fx) }
  end)
end

local PARAM_COLUMNS = { "index", "name", "normalized", "formatted", "min", "max" }

handlers.list_fx_params = function(args)
  local chain = resolve_chain(args)
  local fx = resolve_fx(chain, args.fx)
  local count = fx_call(chain, "GetNumParams", fx)
  local named = S.name_filter(args.name)
  local params, next_offset = S.page(args, count, function(i)
    return args.name == nil or named((select(2, fx_call(chain, "GetParamName", fx, i, ""))))
  end, function(i)
    local info = describe_param(chain, fx, i)
    if args.compact ~= true then return info end
    local row = {}
    for n, column in ipairs(PARAM_COLUMNS) do row[n] = info[column] end
    return row
  end)
  return { fx = fx_name(chain, fx), param_count = count, returned = #params, next_offset = next_offset,
    params = params, columns = args.compact == true and PARAM_COLUMNS or nil }
end

-- Number shown by a plugin for a parameter, for example "-18.0 dB" -> -18,
-- "1.2 kHz" -> 1200, "4.0:1" -> 4.
local INFINITY_SIGN = utf8.char(8734)

local NO_BREAK_SPACE = utf8.char(160)

local NARROW_NO_BREAK_SPACE = utf8.char(8239)

local MINUS_SIGN = utf8.char(8722)

local function parse_display_number(text)
  -- Plugins print infinity as a symbol; that is not a number to solve for.
  if text:find(INFINITY_SIGN, 1, true) or text:lower():find("inf", 1, true) then return nil end
  -- Normalize non-breaking spaces and the Unicode minus (kHs plugins print both); take the unit that follows the number
  -- (plugins sometimes print a second, stale unit: "2.50 s ms").
  local lowered = text:lower():gsub(NO_BREAK_SPACE, " "):gsub(NARROW_NO_BREAK_SPACE, " "):gsub(MINUS_SIGN, "-")
  local number, unit = lowered:match("(-?%d+%.?%d*)%s*(%a*)")
  if not number then return nil end
  local value = tonumber(number)
  if unit == "khz" then
    value = value * 1000
  elseif unit == "s" or unit == "sec" then
    -- Seconds shown for long times: normalize to ms.
    value = value * 1000
  end
  return value
end

local function format_normalized(chain, fx, param, normalized)
  local ok, text = fx_call(chain, "FormatParamValueNormalized", fx, param, normalized, "")
  if not ok then return nil end
  return text
end

-- Finds the normalized value whose displayed number matches `target` by
-- bisection (assumes the display is monotonic in the normalized value).
local function solve_display_number(chain, fx, param, target)
  -- Some plugins format no value but their current one (LoudMax): then the value is set, read back
  -- and put back. shortcut: with automation in a write mode this would be recorded.
  local original
  local function shown(normalized)
    local text = format_normalized(chain, fx, param, normalized)
    if not text or text == "" then
      original = original or fx_call(chain, "GetParamNormalized", fx, param)
      fx_call(chain, "SetParamNormalized", fx, param, normalized)
      local ok, current = fx_call(chain, "GetFormattedParamValue", fx, param, "")
      fx_call(chain, "SetParamNormalized", fx, param, original)
      text = ok and current or nil
    end
    return text and parse_display_number(text)
  end
  -- Some parameters show no number at an end of the range (an infinite ratio, a silent threshold):
  -- search for the outermost numeric point between that end and the other one.
  local lo_bound, hi_bound = 0.0, 1.0
  local low, high = shown(0), shown(1)
  local function outermost(blank, numeric, value)
    for _ = 1, 40 do
      local mid = (blank + numeric) / 2
      local current = shown(mid)
      if current == nil then blank = mid else numeric, value = mid, current end
    end
    return numeric, value
  end
  if high == nil and low ~= nil then
    hi_bound, high = outermost(1.0, 0.0, low)
  elseif low == nil and high ~= nil then
    lo_bound, low = outermost(0.0, 1.0, high)
  end
  if low == nil or high == nil or low == high then
    error(string.format("parameter does not show a numeric value at its ends (low %s, high %s, texts '%s' / '%s'); use display_text or value",
      tostring(low), tostring(high), tostring(format_normalized(chain, fx, param, 0)),
      tostring(format_normalized(chain, fx, param, 1))))
  end
  local ascending = high > low
  local lo, hi = lo_bound, hi_bound
  for _ = 1, 40 do
    local mid = (lo + hi) / 2
    local current = shown(mid)
    if current == nil then error("parameter display could not be parsed") end
    if (current < target) == ascending then lo = mid else hi = mid end
  end
  -- Of the two values around the crossing, take the one that displays closer.
  local best, achieved = lo, shown(lo)
  local upper = shown(hi)
  if achieved == nil or (upper ~= nil and math.abs(upper - target) < math.abs(achieved - target)) then
    best, achieved = hi, upper
  end
  local tolerance = math.max(math.abs(high - low) * 0.01, 0.06)
  if achieved == nil or math.abs(achieved - target) > tolerance then
    error(string.format("display value %s is outside the parameter range (%s to %s; end texts '%s' / '%s')",
      tostring(target), tostring(low), tostring(high),
      tostring(format_normalized(chain, fx, param, lo_bound)), tostring(format_normalized(chain, fx, param, hi_bound))))
  end
  return best
end

-- Finds a normalized value whose displayed text equals `wanted`
-- (case-insensitive), for choice and switch parameters.
local function solve_display_text(chain, fx, param, wanted)
  local steps = 1000
  local matches = {}
  local wanted_lower = wanted:lower()
  for i = 0, steps do
    local normalized = i / steps
    local text = format_normalized(chain, fx, param, normalized)
    if text and text:lower() == wanted_lower then matches[#matches + 1] = normalized end
  end
  if #matches == 0 then error("no value of the parameter displays '" .. wanted .. "'") end
  return matches[math.ceil(#matches / 2)]
end

local function solve_target(chain, fx, param, spec)
  local given = (spec.value ~= nil and 1 or 0) + (spec.display_value ~= nil and 1 or 0)
    + (spec.display_text ~= nil and 1 or 0)
  if given ~= 1 then error("pass exactly one of value, display_value or display_text") end
  if spec.value ~= nil then
    if type(spec.value) ~= "number" then error("value must be a number") end
    return spec.value
  elseif spec.display_value ~= nil then
    if type(spec.display_value) ~= "number" then error("display_value must be a number") end
    return solve_display_number(chain, fx, param, spec.display_value)
  end
  if type(spec.display_text) ~= "string" then error("display_text must be a string") end
  return solve_display_text(chain, fx, param, spec.display_text)
end

-- ReaEQ band types, in the order of the BANDTYPEn named config parameter.
local EQ_TYPES = { [0] = "low_shelf", "high_shelf", "band_alt2", "low_pass", "high_pass", "all_pass",
  "notch", "band_pass", "band", "band_alt", "parallel_band_pass" }
local EQ_KINDS = { Freq = "frequency", Gain = "gain", BW = "bandwidth" }

local function resolve_eq(args)
  local chain = resolve_chain(args)
  local fx = resolve_fx(chain, args.fx)
  if not fx_name(chain, fx):find("ReaEQ", 1, true) then error("FX " .. fx .. " is not a ReaEQ", 0) end
  return chain, fx
end

-- The Q of a band that is this many octaves wide.
local function q_of_bandwidth(octaves)
  local x = math.log(2) / 2 * octaves
  local sinh = (math.exp(x) - math.exp(-x)) / 2
  if sinh > 0 then return 1 / (2 * sinh) end
end

-- The bands of a ReaEQ: "Freq-<name>" starts a band, "Gain-<name>" and "BW-<name>" belong to it.
local function eq_bands(chain, fx)
  local bands = {}
  for i = 0, fx_call(chain, "GetNumParams", fx) - 1 do
    local _, name = fx_call(chain, "GetParamName", fx, i, "")
    local kind, label = name:match("^(%a+)%-(.+)$")
    local key = kind and EQ_KINDS[kind]
    if key then
      if key == "frequency" then bands[#bands + 1] = { band = #bands, name = label } end
      local band = bands[#bands]
      if band then
        local param = describe_param(chain, fx, i)
        band[key] = { param = i, normalized = param.normalized, formatted = param.formatted }
      end
    end
  end
  for _, band in ipairs(bands) do
    local found, kind = fx_call(chain, "GetNamedConfigParm", fx, "BANDTYPE" .. band.band)
    if found then band.type = EQ_TYPES[tonumber(kind)] or kind end
    local has, enabled = fx_call(chain, "GetNamedConfigParm", fx, "BANDENABLED" .. band.band)
    if has then band.enabled = enabled == "1" end
    local octaves = band.bandwidth and tonumber(band.bandwidth.formatted:match("[%d.]+"))
    if octaves then band.q = q_of_bandwidth(octaves) end
  end
  return bands
end

handlers.get_eq_bands = function(args)
  local chain, fx = resolve_eq(args)
  return { fx = fx_name(chain, fx), bands = eq_bands(chain, fx) }
end

-- Sets one ReaEQ band. Every value is checked and solved before the first one is written.
handlers.set_eq_band = function(args)
  local chain, fx = resolve_eq(args)
  local bands = eq_bands(chain, fx)
  local index = require_int(args.band, "band", 0)
  local band = bands[index + 1]
  if not band then error("band " .. index .. " is out of range: this ReaEQ has " .. #bands .. " bands", 0) end
  local type_number
  if args.type ~= nil then
    for number, name in pairs(EQ_TYPES) do
      if name == args.type then type_number = number end
    end
    if not type_number then error("unknown band type " .. tostring(args.type) .. "; use " .. table.concat(EQ_TYPES, ", ", 0), 0) end
  end
  local writes = {}
  for _, entry in ipairs({ { "frequency", "frequency" }, { "gain", "gain_db" }, { "bandwidth", "bandwidth_oct" } }) do
    local key, field = entry[1], entry[2]
    local target = args[field]
    if target ~= nil then
      if type(target) ~= "number" then error(field .. " must be a number", 0) end
      if not band[key] then error("this band has no " .. key .. " parameter", 0) end
      local param = band[key].param
      local low = parse_display_number(format_normalized(chain, fx, param, 0) or "")
      local high = parse_display_number(format_normalized(chain, fx, param, 1) or "")
      if low and high and (target < math.min(low, high) or target > math.max(low, high)) then
        error(string.format("%s %s is outside the range %s to %s", field, tostring(target), tostring(low), tostring(high)), 0)
      end
      writes[#writes + 1] = { param = param, normalized = solve_display_number(chain, fx, param, target) }
    end
  end
  if #writes == 0 and type_number == nil and args.enabled == nil then
    error("nothing to set: give type, frequency, gain_db, q, bandwidth_oct or enabled", 0)
  end
  -- REAPER 7.86 returns false from these writes even when they work, so they are read back.
  local function configure(key, value)
    fx_call(chain, "SetNamedConfigParm", fx, key, value)
    local _, now = fx_call(chain, "GetNamedConfigParm", fx, key)
    if now ~= value then error("REAPER did not set " .. key, 0) end
  end
  return undo("set EQ band", function()
    if type_number then configure("BANDTYPE" .. index, tostring(type_number)) end
    if args.enabled ~= nil then configure("BANDENABLED" .. index, args.enabled and "1" or "0") end
    for _, write in ipairs(writes) do
      if not fx_call(chain, "SetParamNormalized", fx, write.param, write.normalized) then
        error("FX rejected the parameter value", 0)
      end
    end
    return { fx = fx_name(chain, fx), band = eq_bands(chain, fx)[index + 1] }
  end)
end

handlers.set_fx_param = function(args)
  local chain = resolve_chain(args)
  local fx = resolve_fx(chain, args.fx)
  local param = find_param(chain, fx, args.param)
  return undo("set FX parameter", function()
    local normalized = solve_target(chain, fx, param, args)
    if not fx_call(chain, "SetParamNormalized", fx, param, normalized) then
      error("FX rejected the parameter value")
    end
    return describe_param(chain, fx, param)
  end)
end

-- Applies many parameters of one FX in a single undo block. Failures are
-- reported per entry and do not stop the rest.
handlers.set_fx_params = function(args)
  local chain = resolve_chain(args)
  local fx = resolve_fx(chain, args.fx)
  if type(args.params) ~= "table" then error("params must be a list") end
  return undo("set FX parameters", function()
    local results = {}
    for _, entry in ipairs(args.params) do
      local ok, result = pcall(function()
        local param = find_param(chain, fx, entry.param)
        local normalized = solve_target(chain, fx, param, entry)
        if not fx_call(chain, "SetParamNormalized", fx, param, normalized) then
          error("FX rejected the parameter value")
        end
        return describe_param(chain, fx, param)
      end)
      if ok then
        results[#results + 1] = { ok = true, name = result.name, formatted = result.formatted }
      else
        results[#results + 1] = { ok = false, param = entry.param, error = tostring(result) }
      end
    end
    return { fx = fx_name(chain, fx), results = results }
  end)
end

handlers.set_fx_preset = function(args)
  local chain = resolve_chain(args)
  local fx = resolve_fx(chain, args.fx)
  if type(args.preset) ~= "string" or args.preset == "" then error("preset must be a non-empty string") end
  return undo("set FX preset", function()
    if not fx_call(chain, "SetPreset", fx, args.preset) then
      error("preset not found: " .. args.preset)
    end
    local _, name = fx_call(chain, "GetPreset", fx, "")
    return { fx = fx_name(chain, fx), preset = name }
  end)
end

-- The plugin state, so that it can be put back after presets were tried: the plugin's own chunk
-- when it has one (VST, CLAP), otherwise every parameter value.
local function save_fx_state(chain, fx)
  for _, key in ipairs({ "vst_chunk", "clap_chunk" }) do
    local ok, chunk = fx_call(chain, "GetNamedConfigParm", fx, key)
    if ok and chunk ~= "" then
      return function() fx_call(chain, "SetNamedConfigParm", fx, key, chunk) end
    end
  end
  local values = {}
  for p = 0, fx_call(chain, "GetNumParams", fx) - 1 do values[p] = fx_call(chain, "GetParamNormalized", fx, p) end
  return function()
    for p, value in pairs(values) do fx_call(chain, "SetParamNormalized", fx, p, value) end
  end
end

-- REAPER only names the current preset, so each one is selected in turn to read its name; the
-- plugin is then put back as it was (the same preset again when it was unmodified).
handlers.list_fx_presets = function(args)
  local chain = resolve_chain(args)
  local fx = resolve_fx(chain, args.fx)
  local unmodified, current = fx_call(chain, "GetPreset", fx, "")
  local _, count = fx_call(chain, "GetPresetIndex", fx)
  local names = {}
  if count > 0 then
    local restore = save_fx_state(chain, fx)
    reaper.PreventUIRefresh(1)
    for i = 0, count - 1 do
      if fx_call(chain, "SetPresetByIndex", fx, i) then
        local _, name = fx_call(chain, "GetPreset", fx, "")
        names[#names + 1] = name
      end
    end
    restore()
    if unmodified and current ~= "" then fx_call(chain, "SetPreset", fx, current) end
    reaper.PreventUIRefresh(-1)
  end
  return { fx = fx_name(chain, fx), current = unmodified and current or "", count = count, presets = names }
end

-- Moves an FX to another position in the same chain (to_index is its final index).
handlers.move_fx = function(args)
  local chain = resolve_chain(args)
  local fx = resolve_fx(chain, args.fx)
  local target = require_int(args.to_index, "to_index", 0)
  local count = fx_call(chain, "GetCount")
  if target >= count then error("to_index is out of range") end
  return undo("move FX", function()
    if target ~= fx then
      -- CopyToTrack with is_move=true inserts before the destination index.
      local destination = target > fx and target + 1 or target
      fx_call(chain, chain.take and "CopyToTake" or "CopyToTrack", fx, chain.owner, destination, true)
    end
    local fx_list = {}
    for i = 0, fx_call(chain, "GetCount") - 1 do fx_list[#fx_list + 1] = fx_name(chain, i) end
    return { fx = fx_list }
  end)
end

-- Distinct displayed texts of a parameter across its range, for choice
-- parameters (shapes, modes, styles). Returns each text with the first
-- normalized value that shows it.
handlers.list_fx_param_choices = function(args)
  local chain = resolve_chain(args)
  local fx = resolve_fx(chain, args.fx)
  local param = find_param(chain, fx, args.param)
  local steps = args.steps or 400
  local choices, seen = {}, {}
  for i = 0, steps do
    local normalized = i / steps
    local text = format_normalized(chain, fx, param, normalized)
    if text and not seen[text] then
      seen[text] = true
      choices[#choices + 1] = { text = text, normalized = normalized }
      if #choices > 64 then break end
    end
  end
  local _, name = fx_call(chain, "GetParamName", fx, param, "")
  return { param = name, index = param, choices = choices }
end

-- Text a plugin shows for a normalized parameter value, without changing it.
handlers.format_fx_param = function(args)
  local chain = resolve_chain(args)
  local fx = resolve_fx(chain, args.fx)
  local param = find_param(chain, fx, args.param)
  if type(args.value) ~= "number" then error("value must be a number") end
  return { param = param, value = args.value, formatted = format_normalized(chain, fx, param, args.value) }
end

-- Replaces the automation envelope of an FX parameter. Point values are
-- normalized 0..1 plugin values; shape follows REAPER (0 linear, 1 square,
-- 2 slow start/end, 3 fast start, 4 fast end, 5 bezier).
handlers.set_fx_envelope = function(args)
  local chain = resolve_chain(args)
  if chain.input then error("record-input FX have no automation envelopes", 0) end
  local fx = resolve_fx(chain, args.fx)
  local param = find_param(chain, fx, args.param)
  if type(args.points) ~= "table" then error("points must be a list") end
  return undo("set FX envelope", function()
    local envelope = fx_envelope(chain, fx, param, true)
    if not envelope then error("could not create the FX envelope") end
    reaper.DeleteEnvelopePointRange(envelope, -1e9, 1e9)
    for _, point in ipairs(args.points) do
      if type(point.time) ~= "number" or type(point.value) ~= "number" then
        error("each point needs numeric time and value")
      end
      reaper.InsertEnvelopePoint(envelope, point.time, point.value, point.shape or 0, point.tension or 0, false, true)
    end
    reaper.Envelope_SortPoints(envelope)
    return { param = param, points = reaper.CountEnvelopePoints(envelope) }
  end)
end

-- Pin mappings route track channels to FX pins. Each pin has a bitmask of
-- track channels (bit 0 = channel 1, bit 1 = channel 2, ...), low 32 bits only.
handlers.get_fx_pins = function(args)
  local chain = resolve_chain(args)
  local fx = resolve_fx(chain, args.fx)
  local _, input_pins, output_pins = fx_call(chain, "GetIOSize", fx)
  local function read(is_output, count)
    local pins = {}
    for pin = 0, count - 1 do
      local low = fx_call(chain, "GetPinMappings", fx, is_output, pin)
      pins[#pins + 1] = low
    end
    return pins
  end
  return {
    fx = fx_name(chain, fx),
    input_pin_count = input_pins,
    output_pin_count = output_pins,
    inputs = read(0, input_pins),
    outputs = read(1, output_pins),
  }
end

handlers.set_fx_pins = function(args)
  local chain = resolve_chain(args)
  local fx = resolve_fx(chain, args.fx)
  return undo("set FX pins", function()
    for _, entry in ipairs(args.pins) do
      local pin = require_int(entry.pin, "pin", 0)
      local mask = require_int(entry.mask, "mask", 0)
      local is_output = entry.output and 1 or 0
      if not fx_call(chain, "SetPinMappings", fx, is_output, pin, mask, 0) then
        error("REAPER rejected the pin mapping")
      end
    end
    return handlers.get_fx_pins({ track = args.track, item = args.item, input = args.input, fx = args.fx })
  end)
end

-- FX chain files ---------------------------------------------------------------------------------
-- REAPER has no function that writes a plugin preset file, so the state of plugins travels as an FX chain
-- (.RfxChain, the same text REAPER's own "Save FX chain" writes): one unit per plugin, with its state inside.
local function split_lines(text)
  local lines = {}
  for line in (text .. "\n"):gmatch("(.-)\n") do lines[#lines + 1] = line end
  if lines[#lines] == "" then lines[#lines] = nil end
  return lines
end

-- The lines of the track's <FXCHAIN ...> block: lines, first and last line index.
local function fxchain_block(lines)
  local first, depth
  for i, line in ipairs(lines) do
    if not first then
      if line:match("^%s*<FXCHAIN%s*$") then first, depth = i, 1 end
    elseif line:match("^%s*<") then
      depth = depth + 1
    elseif line:match("^%s*>%s*$") then
      depth = depth - 1
      if depth == 0 then return first, i end
    end
  end
  return nil, nil
end

-- Cuts chain lines into plugin units: each starts with a BYPASS line (at depth 0 of the block) and holds
-- the <VST/<JS/<AU/<CLAP block, FXID and WAK. FXID lines are dropped: REAPER makes new ones.
local function chain_units(lines)
  local units, current, depth = {}, nil, 0
  for _, line in ipairs(lines) do
    if depth == 0 and line:match("^%s*BYPASS%s") then
      current = { lines = {}, name = nil }
      units[#units + 1] = current
    end
    if current and not (depth == 0 and line:match("^%s*FXID%s")) then
      current.lines[#current.lines + 1] = line
      if not current.name then current.name = line:match('^%s*<[%u]+%s+"([^"]+)"') or line:match("^%s*<[%u]+%s+(%S+)") end
    end
    if line:match("^%s*<") then depth = depth + 1 elseif line:match("^%s*>%s*$") then depth = depth - 1 end
  end
  return units
end

local function wanted_units(units, selection)
  if selection == nil then return units end
  if type(selection) ~= "table" then error("fx must be a list of indexes or names") end
  local chosen = {}
  for _, ref in ipairs(selection) do
    if type(ref) == "number" then
      local unit = units[ref + 1]
      if not unit then error("fx index is out of range: " .. tostring(ref)) end
      chosen[#chosen + 1] = unit
    else
      local found
      for _, unit in ipairs(units) do
        if unit.name and unit.name:lower():find(tostring(ref):lower(), 1, true) then found = unit; break end
      end
      if not found then error("no FX matches '" .. tostring(ref) .. "'") end
      chosen[#chosen + 1] = found
    end
  end
  return chosen
end

local function track_chain(track)
  local ok, chunk = reaper.GetTrackStateChunk(track, "", false)
  if not ok then error("could not read the track state") end
  local lines = split_lines(chunk)
  local first, last = fxchain_block(lines)
  local inner = {}
  if first then for i = first + 1, last - 1 do inner[#inner + 1] = lines[i] end end
  return lines, first, last, chain_units(inner)
end

-- Writes the FX of a track (all, or those named in `fx`: indexes or name parts) to an .RfxChain file.
handlers.export_fx_chain = function(args)
  local track = resolve_track(args.track)
  if type(args.path) ~= "string" or args.path == "" then error("path must be a non-empty string") end
  local _, _, _, units = track_chain(track)
  if #units == 0 then error("the track has no FX") end
  local chosen = wanted_units(units, args.fx)
  local out = {}
  for _, unit in ipairs(chosen) do for _, line in ipairs(unit.lines) do out[#out + 1] = line end end
  local file, err = io.open(args.path, "wb")
  if not file then error("could not write " .. args.path .. ": " .. tostring(err)) end
  file:write(table.concat(out, "\n") .. "\n")
  file:close()
  local names = {}
  for _, unit in ipairs(chosen) do names[#names + 1] = unit.name end
  return { path = args.path, count = #chosen, plugins = names }
end

-- Puts the FX of an .RfxChain file on a track: mode append (default, after the existing FX) or replace.
handlers.import_fx_chain = function(args)
  local track = resolve_track(args.track)
  if type(args.path) ~= "string" or not file_exists(args.path) then error("path must be an existing .RfxChain file") end
  local mode = args.mode or "append"
  if mode ~= "append" and mode ~= "replace" then error("mode must be append or replace") end
  local file = io.open(args.path, "rb")
  local text = file:read("*a")
  file:close()
  local imported = chain_units(split_lines(text))
  if #imported == 0 then error("the file holds no FX (no BYPASS lines)") end
  local lines, first, last, current = track_chain(track)
  local block = { "<FXCHAIN", "SHOW 0", "LASTSEL 0", "DOCKED 0" }
  if mode == "append" then
    for _, unit in ipairs(current) do for _, line in ipairs(unit.lines) do block[#block + 1] = line end end
  end
  for _, unit in ipairs(imported) do for _, line in ipairs(unit.lines) do block[#block + 1] = line end end
  block[#block + 1] = ">"
  local result = {}
  if first then
    for i = 1, first - 1 do result[#result + 1] = lines[i] end
    for _, line in ipairs(block) do result[#result + 1] = line end
    for i = last + 1, #lines do result[#result + 1] = lines[i] end
  else  -- no FX chain yet: before the closing > of the track
    for i = 1, #lines - 1 do result[#result + 1] = lines[i] end
    for _, line in ipairs(block) do result[#result + 1] = line end
    result[#result + 1] = lines[#lines]
  end
  return undo("import FX chain", function()
    if not reaper.SetTrackStateChunk(track, table.concat(result, "\n") .. "\n", false) then
      error("REAPER refused the track state")
    end
    local names = {}
    for _, unit in ipairs(imported) do names[#names + 1] = unit.name end
    return { path = args.path, mode = mode, added = #imported, plugins = names, fx_count = reaper.TrackFX_GetCount(track) }
  end)
end

return handlers
