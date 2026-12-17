local bridge = require("lobby.bridge")
local util = require("lobby.util")

local M = {}

---@type table<string, integer> terminalId → bufnr
local buffers = {}
local enabled = false

local function append_output(bufnr, data)
  if not vim.api.nvim_buf_is_valid(bufnr) then
    return
  end
  local text = data
  -- normalize CR
  text = text:gsub("\r\n", "\n"):gsub("\r", "\n")
  local parts = vim.split(text, "\n", { plain = true })
  vim.bo[bufnr].modifiable = true
  local last = vim.api.nvim_buf_line_count(bufnr)
  local last_line = vim.api.nvim_buf_get_lines(bufnr, last - 1, last, false)[1] or ""
  if #parts == 1 then
    vim.api.nvim_buf_set_lines(bufnr, last - 1, last, false, { last_line .. parts[1] })
  else
    local first = last_line .. parts[1]
    local new_lines = { first }
    for i = 2, #parts do
      table.insert(new_lines, parts[i])
    end
    vim.api.nvim_buf_set_lines(bufnr, last - 1, last, false, new_lines)
  end
  vim.bo[bufnr].modifiable = false
  local win = vim.fn.bufwinid(bufnr)
  if win ~= -1 then
    local lc = vim.api.nvim_buf_line_count(bufnr)
    vim.api.nvim_win_set_cursor(win, { lc, 0 })
  end
end

local function ensure_buffer(terminal_id, title)
  if buffers[terminal_id] and vim.api.nvim_buf_is_valid(buffers[terminal_id]) then
    return buffers[terminal_id]
  end
  local bufnr = vim.api.nvim_create_buf(true, true)
  vim.api.nvim_buf_set_name(bufnr, "lobby-terminal://" .. terminal_id)
  vim.bo[bufnr].buftype = "nofile"
  vim.bo[bufnr].bufhidden = "hide"
  vim.bo[bufnr].swapfile = false
  vim.bo[bufnr].modifiable = false
  vim.bo[bufnr].filetype = "lobby-terminal"
  vim.b[bufnr].lobby_terminal_id = terminal_id
  buffers[terminal_id] = bufnr

  vim.keymap.set("n", "i", function()
    vim.ui.input({ prompt = "Lobby terminal> " }, function(input)
      if input then
        bridge.request("terminalInput", {
          terminalId = terminal_id,
          data = input .. "\n",
        })
      end
    end)
  end, { buffer = bufnr, desc = "Send line to Lobby terminal" })

  vim.keymap.set("n", "a", function()
    vim.ui.input({ prompt = "Lobby terminal> " }, function(input)
      if input then
        bridge.request("terminalInput", {
          terminalId = terminal_id,
          data = input .. "\n",
        })
      end
    end)
  end, { buffer = bufnr, desc = "Send line to Lobby terminal" })

  vim.keymap.set("n", "q", function()
    bridge.request("terminalClose", { terminalId = terminal_id })
    vim.cmd("bdelete!")
  end, { buffer = bufnr, desc = "Close Lobby terminal" })

  vim.cmd("botright split")
  vim.api.nvim_set_current_buf(bufnr)
  vim.api.nvim_buf_set_lines(bufnr, 0, -1, false, { "-- " .. (title or "Lobby Terminal") .. " (press i to send a line, q to close) --", "" })
  return bufnr
end

function M.on_opened(msg)
  if not enabled then
    return
  end
  ensure_buffer(msg.terminalId, msg.title or "Lobby Terminal")
end

function M.on_output(msg)
  local bufnr = buffers[msg.terminalId]
  if not bufnr then
    bufnr = ensure_buffer(msg.terminalId, "Lobby Terminal")
  end
  local raw = msg.dataBase64
  if not raw then
    return
  end
  local ok, data = pcall(vim.base64.decode, raw)
  if not ok or not data then
    return
  end
  append_output(bufnr, data)
end

function M.on_closed(msg)
  local bufnr = buffers[msg.terminalId]
  buffers[msg.terminalId] = nil
  if bufnr and vim.api.nvim_buf_is_valid(bufnr) then
    util.notify("Lobby terminal closed" .. (msg.reason and (" (" .. msg.reason .. ")") or ""))
  end
end

function M.open()
  if not enabled then
    util.notify("Not in a Lobby session", vim.log.levels.WARN)
    return
  end
  local res, err = bridge.request("openTerminal", {
    cols = 80,
    rows = 24,
    cwd = vim.fn.getcwd(),
    title = "Lobby",
  })
  if err then
    util.notify("Open terminal failed: " .. err, vim.log.levels.ERROR)
    return
  end
  ensure_buffer(res.terminalId, "Lobby Terminal")
end

function M.start()
  enabled = true
end

function M.stop()
  enabled = false
  for id, bufnr in pairs(buffers) do
    if vim.api.nvim_buf_is_valid(bufnr) then
      pcall(vim.api.nvim_buf_delete, bufnr, { force = true })
    end
    buffers[id] = nil
  end
end

return M
