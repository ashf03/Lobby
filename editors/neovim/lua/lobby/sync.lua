local bridge = require("lobby.bridge")
local util = require("lobby.util")

local uv = vim.uv or vim.loop

local M = {}

---@type table<integer, {path: string, applying: boolean, detach: fun()|nil}>
local bound = {}
local debounce = {}
local enabled = false

local function flush(bufnr)
  local meta = bound[bufnr]
  if not meta or meta.applying or not enabled then
    return
  end
  local text = util.buffer_text(bufnr)
  bridge.request("setDocText", { path = meta.path, text = text })
end

local function schedule_flush(bufnr)
  if debounce[bufnr] then
    debounce[bufnr]:stop()
    debounce[bufnr]:close()
  end
  local timer = uv.new_timer()
  debounce[bufnr] = timer
  timer:start(32, 0, vim.schedule_wrap(function()
    timer:stop()
    timer:close()
    debounce[bufnr] = nil
    flush(bufnr)
  end))
end

local function bind_buf(bufnr)
  if bound[bufnr] or not enabled then
    return
  end
  if vim.bo[bufnr].buftype ~= "" then
    return
  end
  local path = util.workspace_path(bufnr)
  if not path then
    return
  end
  local text = util.buffer_text(bufnr)
  local res, err = bridge.request("bindDoc", { path = path, text = text })
  if err then
    util.notify("bindDoc failed: " .. err, vim.log.levels.WARN)
    return
  end
  if res and res.skipped then
    return
  end

  local meta = { path = path, applying = false, detach = nil }
  bound[bufnr] = meta

  local ok_attach = vim.api.nvim_buf_attach(bufnr, false, {
    on_lines = function()
      if not bound[bufnr] or bound[bufnr].applying then
        return
      end
      schedule_flush(bufnr)
    end,
    on_detach = function()
      M.unbind_buf(bufnr)
    end,
  })
  if not ok_attach then
    bound[bufnr] = nil
    bridge.request("unbindDoc", { path = path })
  end
end

function M.unbind_buf(bufnr)
  local meta = bound[bufnr]
  if not meta then
    return
  end
  if debounce[bufnr] then
    pcall(function()
      debounce[bufnr]:stop()
      debounce[bufnr]:close()
    end)
    debounce[bufnr] = nil
  end
  bridge.request("unbindDoc", { path = meta.path })
  bound[bufnr] = nil
end

function M.on_doc_change(msg)
  local path = msg.path
  local text = msg.text or ""
  for bufnr, meta in pairs(bound) do
    if meta.path == path and vim.api.nvim_buf_is_valid(bufnr) then
      if util.buffer_text(bufnr) == text then
        return
      end
      meta.applying = true
      util.set_buffer_text(bufnr, text)
      meta.applying = false
      return
    end
  end
end

function M.start()
  enabled = true
  for _, bufnr in ipairs(vim.api.nvim_list_bufs()) do
    if vim.api.nvim_buf_is_loaded(bufnr) then
      bind_buf(bufnr)
    end
  end
  vim.api.nvim_create_autocmd({ "BufReadPost", "BufNewFile" }, {
    group = vim.api.nvim_create_augroup("LobbySync", { clear = true }),
    callback = function(args)
      bind_buf(args.buf)
    end,
  })
end

function M.stop()
  enabled = false
  pcall(vim.api.nvim_del_augroup_by_name, "LobbySync")
  for bufnr in pairs(vim.deepcopy(bound)) do
    M.unbind_buf(bufnr)
  end
  bound = {}
end

function M.path_for_buf(bufnr)
  local meta = bound[bufnr or 0]
  return meta and meta.path or util.workspace_path(bufnr)
end

return M
