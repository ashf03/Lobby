local session = require("lobby.session")

local M = {}

function M.setup(opts)
  vim.g.lobby = vim.tbl_deep_extend("force", vim.g.lobby or {}, opts or {})
end

function M.start()
  session.start()
end

function M.join(code)
  session.join(code)
end

function M.leave()
  session.leave()
end

function M.copy_code()
  session.copy_code()
end

function M.terminal()
  session.open_terminal()
end

function M.status()
  local s = vim.g.lobby_status
  if s and s ~= "" then
    vim.notify(s, vim.log.levels.INFO, { title = "Lobby" })
  else
    vim.notify("Not in a Lobby session", vim.log.levels.INFO, { title = "Lobby" })
  end
end

return M
