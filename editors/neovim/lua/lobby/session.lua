local bridge = require("lobby.bridge")
local config = require("lobby.config")
local presence = require("lobby.presence")
local sync = require("lobby.sync")
local terminal = require("lobby.terminal")
local util = require("lobby.util")

local M = {}

local info = nil
local peer_count = 1
local wired = false

local function refresh_status()
  if not info then
    vim.g.lobby_status = ""
    vim.g.lobby_join_code = ""
    return
  end
  local code = info.session and info.session.joinCode or "?"
  local suffix = peer_count > 1 and (" · " .. peer_count) or ""
  vim.g.lobby_status = "Lobby: " .. code .. suffix
  vim.g.lobby_join_code = code
end

local function wire_events()
  if wired then
    return
  end
  wired = true
  bridge.on("session", function(msg)
    info = msg.info
    refresh_status()
  end)
  bridge.on("docChange", function(msg)
    sync.on_doc_change(msg)
  end)
  bridge.on("presence", function(msg)
    presence.on_presence(msg)
  end)
  bridge.on("presenceState", function(msg)
    presence.on_presence_state(msg)
  end)
  bridge.on("peerLeft", function(msg)
    presence.on_peer_left(msg)
  end)
  bridge.on("peerJoined", function(msg)
    local name = msg.participant and msg.participant.displayName or "peer"
    util.notify(name .. " joined")
  end)
  bridge.on("terminalOpened", function(msg)
    terminal.on_opened(msg)
  end)
  bridge.on("terminalOutput", function(msg)
    terminal.on_output(msg)
  end)
  bridge.on("terminalClosed", function(msg)
    terminal.on_closed(msg)
  end)
  bridge.on("sessionEnd", function(msg)
    util.notify(
      "Session ended" .. (msg.reason and (" (" .. msg.reason .. ")") or ""),
      vim.log.levels.WARN
    )
    M._cleanup_local()
  end)
  bridge.on("error", function(msg)
    util.notify(msg.message or "error", vim.log.levels.ERROR)
  end)
  bridge.on("bridgeExit", function()
    M._cleanup_local()
  end)
end

function M._cleanup_local()
  sync.stop()
  presence.stop()
  terminal.stop()
  info = nil
  peer_count = 1
  refresh_status()
end

function M.in_session()
  return info ~= nil
end

function M.info()
  return info
end

function M.start()
  if M.in_session() then
    util.notify("Already in a session — :LobbyLeave first", vim.log.levels.WARN)
    return
  end
  wire_events()
  if not bridge.start() then
    return
  end
  local cfg = config.get()
  local _, err = bridge.request("connect", {
    url = cfg.server_url,
    displayName = config.display_name(),
  })
  if err then
    util.notify("Connect failed: " .. err, vim.log.levels.ERROR)
    return
  end
  local root = vim.fn.getcwd()
  local res, err2 = bridge.request("createSession", { hostRootPath = root })
  if err2 then
    util.notify("Start failed: " .. err2, vim.log.levels.ERROR)
    return
  end
  info = res
  presence.set_self(info.self and info.self.id)
  peer_count = 1
  refresh_status()
  sync.start()
  presence.start({
    on_count = function(n)
      peer_count = n
      refresh_status()
    end,
  })
  terminal.start()
  local code = info.session.joinCode
  vim.fn.setreg("+", code)
  util.notify("Session started. Join code " .. code .. " copied to clipboard.")
end

function M.join(code)
  if M.in_session() then
    util.notify("Already in a session — :LobbyLeave first", vim.log.levels.WARN)
    return
  end
  if not code or code == "" then
    code = vim.fn.input("Lobby join code: ")
  end
  code = vim.trim(code or "")
  if #code < 4 then
    util.notify("Invalid join code", vim.log.levels.ERROR)
    return
  end
  wire_events()
  if not bridge.start() then
    return
  end
  local cfg = config.get()
  local _, err = bridge.request("connect", {
    url = cfg.server_url,
    displayName = config.display_name(),
  })
  if err then
    util.notify("Connect failed: " .. err, vim.log.levels.ERROR)
    return
  end
  local res, err2 = bridge.request("joinSession", { joinCode = code })
  if err2 then
    util.notify("Join failed: " .. err2, vim.log.levels.ERROR)
    return
  end
  info = res
  presence.set_self(info.self and info.self.id)
  peer_count = 1
  refresh_status()
  sync.start()
  presence.start({
    on_count = function(n)
      peer_count = n
      refresh_status()
    end,
  })
  terminal.start()
  local role = info.self and info.self.role or "?"
  util.notify("Joined " .. info.session.joinCode .. " as " .. role)
end

function M.leave()
  if not M.in_session() and not bridge.is_running() then
    util.notify("Not in a Lobby session")
    return
  end
  bridge.request("leave", {})
  M._cleanup_local()
  bridge.stop()
  util.notify("Left Lobby session.")
end

function M.copy_code()
  local code = vim.g.lobby_join_code
  if not code or code == "" then
    util.notify("Not in a Lobby session")
    return
  end
  vim.fn.setreg("+", code)
  util.notify("Join code " .. code .. " copied.")
end

function M.open_terminal()
  terminal.open()
end

return M
