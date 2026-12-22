-- A window with the latest calls the reaper-mcp-rs bridge ran, newest first, and a switch that
-- pauses changes. Run it from the action list while the bridge runs; the button or the P key
-- toggles the pause, Esc closes the window. Closing it does not resume a paused bridge.
local script_dir = debug.getinfo(1, "S").source:sub(2):match("^(.*)[/\\]") or "."
local call_log = dofile(script_dir .. "/call_log.lua")
local ipc_dir = os.getenv("REAPER_MCP_DIR") or (reaper.GetResourcePath() .. package.config:sub(1, 1) .. "reaper-mcp-bridge")

-- Running the action again closes this copy and opens a new one, without REAPER asking.
if reaper.set_action_options then reaper.set_action_options(3) end

local ROW = 18
local lines, paused = {}, false
local next_read, was_down = 0, false
local colors = { ok = { 0.75, 0.75, 0.75 }, error = { 1, 0.45, 0.4 }, refused = { 1, 0.75, 0.3 } }

local function text(x, y, value, color)
  gfx.set(color[1], color[2], color[3])
  gfx.x, gfx.y = x, y
  gfx.drawstr(value)
end

local function draw()
  gfx.set(0.3, 0.3, 0.3)
  gfx.rect(8, 8, 130, 24, true)
  text(18, 13, paused and "Resume changes" or "Pause changes", { 1, 1, 1 })
  if paused then
    text(150, 13, "PAUSED: changes are refused", colors.refused)
  else
    text(150, 13, "changes are allowed", colors.ok)
  end
  text(8, 42, "time", { 0.5, 0.5, 0.5 })
  text(80, 42, "status", { 0.5, 0.5, 0.5 })
  text(150, 42, "ms", { 0.5, 0.5, 0.5 })
  text(220, 42, "call", { 0.5, 0.5, 0.5 })
  local y = 42 + ROW
  for i = #lines, 1, -1 do
    if y > gfx.h - ROW then break end
    local time, status, milliseconds, command = lines[i]:match("^(%d+)\t(%a+)\t(%d+)\t(.*)$")
    if time then
      local color = colors[status] or colors.ok
      text(8, y, os.date("%H:%M:%S", tonumber(time)), color)
      text(80, y, status, color)
      text(150, y, milliseconds, color)
      text(220, y, command, color)
      y = y + ROW
    end
  end
end

local function loop()
  local key = gfx.getchar()
  if key < 0 or key == 27 then return gfx.quit() end
  local down = gfx.mouse_cap & 1 == 1
  local clicked = down and not was_down and gfx.mouse_x >= 8 and gfx.mouse_x < 138 and gfx.mouse_y >= 8 and gfx.mouse_y < 32
  was_down = down
  if clicked or key == string.byte("p") then
    call_log.set_paused(ipc_dir, not call_log.paused(ipc_dir))
    next_read = 0
  end
  if reaper.time_precise() >= next_read then
    next_read = reaper.time_precise() + 0.5
    lines, paused = call_log.read(ipc_dir), call_log.paused(ipc_dir)
  end
  draw()
  gfx.update()
  reaper.defer(loop)
end

gfx.init("reaper-mcp call log", 480, 420)
gfx.setfont(1, "sans-serif", 15)
loop()
