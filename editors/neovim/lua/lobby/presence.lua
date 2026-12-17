local bridge = require("lobby.bridge")
local config = require("lobby.config")
local sync = require("lobby.sync")
local util = require("lobby.util")

local uv = vim.uv or vim.loop

local M = {}

local ns = vim.api.nvim_create_namespace("lobby_presence")
local peers = {}
local self_id = nil
local peer_count = 1
local timer = nil
local on_count = nil

local function offset_at(bufnr, row, col)
  -- 0-based row/col → document offset (byte length; ASCII-safe MVP)
  local lines = vim.api.nvim_buf_get_lines(bufnr, 0, row, false)
  local off = 0
  for _, line in ipairs(lines) do
    off = off + #line + 1
  end
  local cur = vim.api.nvim_buf_get_lines(bufnr, row, row + 1, false)[1] or ""
  off = off + math.min(col, #cur)
  return off
end

local function publish()
  local bufnr = vim.api.nvim_get_current_buf()
  local path = sync.path_for_buf(bufnr)
  if not path then
    bridge.request("updatePresence", {
      displayName = config.display_name(),
      activePath = vim.NIL,
      cursor = vim.NIL,
      selection = vim.NIL,
    })
    return
  end
  local pos = vim.api.nvim_win_get_cursor(0)
  local row, col = pos[1] - 1, pos[2]
  local head = offset_at(bufnr, row, col)
  bridge.request("updatePresence", {
    displayName = config.display_name(),
    activePath = path,
    cursor = {
      path = path,
      offset = head,
      line = row,
      column = col,
    },
    selection = {
      path = path,
      anchorOffset = head,
      headOffset = head,
      anchorLine = row,
      anchorColumn = col,
      headLine = row,
      headColumn = col,
    },
  })
end

local function schedule_publish()
  if timer then
    timer:stop()
    timer:close()
  end
  timer = uv.new_timer()
  timer:start(50, 0, vim.schedule_wrap(function()
    timer:stop()
    timer:close()
    timer = nil
    publish()
  end))
end

local function clear_marks(bufnr)
  vim.api.nvim_buf_clear_namespace(bufnr, ns, 0, -1)
end

local function render()
  for _, bufnr in ipairs(vim.api.nvim_list_bufs()) do
    if vim.api.nvim_buf_is_loaded(bufnr) then
      clear_marks(bufnr)
      local path = sync.path_for_buf(bufnr)
      if path then
        for _, p in pairs(peers) do
          if p.cursor and p.cursor.path == path then
            local text = util.buffer_text(bufnr)
            local off = math.min(p.cursor.offset or 0, #text)
            -- map offset → line/col (byte-oriented approximation)
            local line = 0
            local col = 0
            local seen = 0
            local lines = vim.api.nvim_buf_get_lines(bufnr, 0, -1, false)
            for i, l in ipairs(lines) do
              local len = #l + 1
              if seen + len > off or i == #lines then
                line = i - 1
                col = math.max(0, off - seen)
                col = math.min(col, #l)
                break
              end
              seen = seen + len
            end
            local color = p.color or "#4FC3F7"
            local hl = "LobbyPeer_" .. (p.participantId:gsub("%W", "_"))
            pcall(vim.api.nvim_set_hl, 0, hl, { fg = color, italic = true })
            vim.api.nvim_buf_set_extmark(bufnr, ns, line, col, {
              virt_text = { { " " .. (p.displayName or "?"), hl } },
              virt_text_pos = "inline",
              hl_mode = "combine",
            })
          end
        end
      end
    end
  end
end

function M.set_self(id)
  self_id = id
end

function M.on_presence(msg)
  local p = msg.presence
  if not p or p.participantId == self_id then
    return
  end
  peers[p.participantId] = p
  peer_count = 1
  for _ in pairs(peers) do
    peer_count = peer_count + 1
  end
  if on_count then
    on_count(peer_count)
  end
  render()
end

function M.on_presence_state(msg)
  peers = {}
  for _, p in ipairs(msg.peers or {}) do
    if p.participantId ~= self_id then
      peers[p.participantId] = p
    end
  end
  peer_count = 1
  for _ in pairs(peers) do
    peer_count = peer_count + 1
  end
  if on_count then
    on_count(peer_count)
  end
  render()
end

function M.on_peer_left(msg)
  if msg.participantId then
    peers[msg.participantId] = nil
  end
  peer_count = 1
  for _ in pairs(peers) do
    peer_count = peer_count + 1
  end
  if on_count then
    on_count(peer_count)
  end
  render()
end

function M.start(opts)
  on_count = opts and opts.on_count
  peer_count = 1
  if on_count then
    on_count(peer_count)
  end
  vim.api.nvim_create_autocmd({ "CursorMoved", "CursorMovedI", "BufEnter" }, {
    group = vim.api.nvim_create_augroup("LobbyPresence", { clear = true }),
    callback = function()
      schedule_publish()
    end,
  })
  schedule_publish()
end

function M.stop()
  pcall(vim.api.nvim_del_augroup_by_name, "LobbyPresence")
  if timer then
    pcall(function()
      timer:stop()
      timer:close()
    end)
    timer = nil
  end
  peers = {}
  for _, bufnr in ipairs(vim.api.nvim_list_bufs()) do
    if vim.api.nvim_buf_is_loaded(bufnr) then
      clear_marks(bufnr)
    end
  end
end

function M.peer_count()
  return peer_count
end

return M
