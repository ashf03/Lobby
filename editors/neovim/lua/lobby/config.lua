local M = {}

M.defaults = {
  server_url = "ws://127.0.0.1:7420/v0/ws",
  display_name = "",
  --- "bun" | "node" | nil (auto)
  runtime = nil,
}

function M.get()
  local user = vim.g.lobby or {}
  return vim.tbl_deep_extend("force", {}, M.defaults, user)
end

function M.display_name()
  local cfg = M.get()
  if cfg.display_name and cfg.display_name ~= "" then
    return cfg.display_name
  end
  return vim.env.USER or vim.env.USERNAME or "neovim"
end

return M
