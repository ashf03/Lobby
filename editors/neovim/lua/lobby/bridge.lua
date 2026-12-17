local config = require("lobby.config")
local util = require("lobby.util")

local uv = vim.uv or vim.loop

local M = {}

---@type integer|nil
local job_id = nil
local next_id = 1
local pending = {}
local listeners = {}
local ready = false
local stdout_buf = ""

local function find_runtime()
  local cfg = config.get()
  if cfg.runtime == "bun" or cfg.runtime == "node" then
    return cfg.runtime
  end
  if vim.fn.executable("bun") == 1 then
    return "bun"
  end
  if vim.fn.executable("node") == 1 then
    return "node"
  end
  return nil
end

local function dispatch_event(msg)
  local event = msg.event
  if not event then
    return
  end
  if event == "ready" then
    ready = true
  end
  local list = listeners[event]
  if list then
    for _, cb in ipairs(list) do
      pcall(cb, msg)
    end
  end
  local any = listeners["*"]
  if any then
    for _, cb in ipairs(any) do
      pcall(cb, msg)
    end
  end
end

local function handle_line(line)
  line = vim.trim(line)
  if line == "" then
    return
  end
  local ok, msg = pcall(vim.json.decode, line)
  if not ok or type(msg) ~= "table" then
    return
  end
  if msg.id ~= nil and msg.ok ~= nil then
    local p = pending[msg.id]
    if p then
      pending[msg.id] = nil
      if msg.ok then
        p.resolve(msg.result)
      else
        p.reject(msg.error or "bridge error")
      end
    end
  elseif msg.event then
    dispatch_event(msg)
  end
end

local function on_stdout(_job, data, _event)
  if type(data) ~= "table" then
    return
  end
  for i, chunk in ipairs(data) do
    if i < #data then
      handle_line(stdout_buf .. chunk)
      stdout_buf = ""
    elseif chunk ~= "" then
      stdout_buf = stdout_buf .. chunk
    end
  end
end

local function on_exit(_job, _code, _event)
  job_id = nil
  ready = false
  for id, p in pairs(pending) do
    pending[id] = nil
    p.reject("bridge exited")
  end
  dispatch_event({ event = "bridgeExit" })
end

function M.is_running()
  return job_id ~= nil
end

function M.on(event, cb)
  listeners[event] = listeners[event] or {}
  table.insert(listeners[event], cb)
  return function()
    local list = listeners[event]
    if not list then
      return
    end
    for i, fn in ipairs(list) do
      if fn == cb then
        table.remove(list, i)
        break
      end
    end
  end
end

function M.start()
  if job_id then
    return true
  end
  local script = util.bridge_script()
  if vim.fn.filereadable(script) == 0 then
    util.notify(
      "Bridge not built. From repo root: bun install && bun run --filter @lobby/neovim-bridge build",
      vim.log.levels.ERROR
    )
    return false
  end
  local runtime = find_runtime()
  if not runtime then
    util.notify("Need bun or node on PATH to run the Lobby Neovim bridge", vim.log.levels.ERROR)
    return false
  end
  ready = false
  stdout_buf = ""
  job_id = vim.fn.jobstart({ runtime, script }, {
    rpc = false,
    width = 80,
    pty = false,
    stdout_buffered = false,
    stderr_buffered = false,
    on_stdout = on_stdout,
    on_stderr = function(_, data)
      if type(data) == "table" then
        for _, line in ipairs(data) do
          if line ~= "" then
            util.notify("bridge: " .. line, vim.log.levels.WARN)
          end
        end
      end
    end,
    on_exit = on_exit,
  })
  if job_id <= 0 then
    job_id = nil
    util.notify("Failed to start Lobby bridge", vim.log.levels.ERROR)
    return false
  end
  -- wait briefly for ready
  local t0 = uv.now()
  while not ready and uv.now() - t0 < 3000 do
    vim.wait(20)
  end
  return true
end

function M.stop()
  if job_id then
    pcall(function()
      M.request("close", {})
    end)
    vim.fn.jobstop(job_id)
    job_id = nil
  end
  ready = false
  pending = {}
end

function M.request(method, params)
  if not job_id then
    return nil, "bridge not running"
  end
  local id = next_id
  next_id = next_id + 1
  local result, err
  local done = false
  pending[id] = {
    resolve = function(r)
      result = r
      done = true
    end,
    reject = function(e)
      err = e
      done = true
    end,
  }
  local payload = vim.json.encode({
    id = id,
    method = method,
    params = params or {},
  })
  local ok = vim.fn.chansend(job_id, payload .. "\n")
  if ok == 0 then
    pending[id] = nil
    return nil, "failed to write to bridge"
  end
  local t0 = uv.now()
  while not done and uv.now() - t0 < 15000 do
    vim.wait(20)
  end
  if not done then
    pending[id] = nil
    return nil, "bridge timeout: " .. method
  end
  if err then
    return nil, err
  end
  return result
end

return M
