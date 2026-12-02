-- Project notes, title and author, and ExtState: notes and state an agent leaves for the next
-- session. Loaded by reaper_mcp_handlers.lua with the shared helpers and the handlers table.

local S, handlers = ...

local get_project_string, project_path, set_project_string = S.get_project_string, S.project_path, S.set_project_string

-- REAPER's API cannot read or set "show notes on project load"; the saved file has it as the
-- first number of the NOTES block. nil when the project was never saved.
local function show_on_load()
  local path = project_path()
  if not path or path == "" then return nil end
  local file = io.open(path, "rb")
  if not file then return nil end
  local flag
  for line in file:lines() do
    flag = line:match("^%s*<NOTES%s+(%d+)")
    if flag or line:match("^%s*<NOTES%s*$") then break end
    if line:match("^%s*<TRACK") then break end
  end
  file:close()
  return flag ~= nil and tonumber(flag) & 1 == 1
end

local function describe_notes()
  return {
    -- A reopened project gives its notes back with CR LF line ends.
    notes = (reaper.GetSetProjectNotes(0, false, ""):gsub("\r\n", "\n")),
    title = get_project_string("PROJECT_TITLE"),
    author = get_project_string("PROJECT_AUTHOR"),
    show_on_load = show_on_load(),
  }
end

handlers.get_project_notes = function()
  return describe_notes()
end

handlers.set_project_notes = function(args)
  if args.notes == nil and args.title == nil and args.author == nil then
    error("give notes, title or author", 0)
  end
  for _, field in ipairs({ "notes", "title", "author" }) do
    if args[field] ~= nil and type(args[field]) ~= "string" then error(field .. " must be a string", 0) end
  end
  if args.notes ~= nil then reaper.GetSetProjectNotes(0, true, args.notes) end
  if args.title ~= nil then set_project_string("PROJECT_TITLE", args.title) end
  if args.author ~= nil then set_project_string("PROJECT_AUTHOR", args.author) end
  reaper.MarkProjectDirty(0)
  return describe_notes()
end

-- Checks scope, section and (when needed) key; returns whether the scope is the project.
local function ext_target(args, need_key)
  local scope = args.scope or "project"
  if scope ~= "project" and scope ~= "global" then error('scope must be "project" or "global"', 0) end
  if type(args.section) ~= "string" or args.section == "" then error("section must be a non-empty string", 0) end
  if need_key and (type(args.key) ~= "string" or args.key == "") then error("key must be a non-empty string", 0) end
  return scope == "project", scope
end

handlers.get_ext_state = function(args)
  local in_project, scope = ext_target(args, args.scope == "global")
  local result = { scope = scope, section = args.section }
  if args.key == nil then
    -- Every key of the section; only the project's ExtState can be listed. REAPER saves project
    -- keys in upper case and finds them in any case.
    local values, i = {}, 0
    while true do
      local found, key, value = reaper.EnumProjExtState(0, args.section, i)
      if not found then break end
      values[key] = value
      i = i + 1
    end
    result.values = values
    return result
  end
  ext_target(args, true)
  result.key = args.key
  if in_project then
    local length, value = reaper.GetProjExtState(0, args.section, args.key)
    if length > 0 then result.value = value end
  elseif reaper.HasExtState(args.section, args.key) then
    result.value = reaper.GetExtState(args.section, args.key)
  end
  return result
end

handlers.set_ext_state = function(args)
  local in_project, scope = ext_target(args, true)
  if type(args.value) ~= "string" then error("value must be a string", 0) end
  local result = { scope = scope, section = args.section, key = args.key, value = args.value }
  if in_project then
    reaper.SetProjExtState(0, args.section, args.key, args.value)
  else
    result.persist = args.persist == true
    reaper.SetExtState(args.section, args.key, args.value, result.persist)
  end
  return result
end

handlers.delete_ext_state = function(args)
  local in_project, scope = ext_target(args, true)
  if in_project then
    -- An empty value removes the key from the project.
    reaper.SetProjExtState(0, args.section, args.key, "")
  else
    reaper.DeleteExtState(args.section, args.key, true)
  end
  return { scope = scope, section = args.section, key = args.key, deleted = true }
end
